//! Scoped result domains for exact Linux syscall wrappers.
pub(super) mod metadata;
mod review;
mod outcomes;
pub(crate) use review::*;
pub(super) mod scalar;
use super::{hash, native, obligations, primitive_contracts, validation, BTreeMap, BTreeSet, Package, Result};
use llmlang_spg::canonical_ast::scoped_syscall::{declaration, resource_policy, returned_prefix, Family, ResourcePolicy};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::ops::Range;
use std::sync::Arc;

const SCHEMA: &str = "llmlang-linux-syscall-contracts/v3";
mod archive;
pub(crate) use archive::archive;
const RANGE: &str = "abi_result_range(";
pub(super) const READ_PREFIX: &str = "read_writes_prefix(dst)";
const ERRNO_WORDS: (i64, i64) = (-4095, -1);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registry {
    schema: String,
    kernel_commit: String,
    assumptions: Vec<Environment>,
    abi_call_sources: Vec<String>,
    abi_error_sources: Vec<String>,
    legacy_builtin_implementations: BTreeMap<String, String>,
    wrappers: BTreeMap<String, Entry>,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
enum Entry {
    Recorded {
        syscall: String,
        number: u16,
        provided_contract_hash: String,
        primitive_implementation_hash: String,
        outcome: Outcome,
        effects: Vec<Effect>,
        sources: Vec<String>,
        declaration: Declaration,
    },
    Revoked {
        reason: String,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    conditions: Clause,
    success: Clause,
    errors: Errors,
    observable_effects: Clause,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    qualifications: Vec<Clause>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Clause {
    text: String,
    sources: Vec<String>,
}

impl Clause {
    fn valid(&self) -> bool {
        !self.text.trim().is_empty() && !self.sources.is_empty()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Errors {
    None { clause: Clause },
    Exceptional { clause: Clause },
    Documented { clause: Clause },
    Open { clause: Clause },
}

impl Declaration {
    fn valid(&self, outcome: &Outcome) -> bool {
        let errors_valid = match &self.errors {
            Errors::None { clause } => clause.valid() && !outcome.can_fail(),
            Errors::Exceptional { clause } => {
                clause.valid()
                    && matches!(outcome, Outcome::DedicatedContinuation { mode, .. }
                    if !matches!(mode, Continuation::SharedStackChild))
            }
            Errors::Documented { clause } => clause.valid() && outcome.can_fail(),
            Errors::Open { clause } => {
                clause.valid()
                    && outcome.can_fail()
                    && !matches!(outcome, Outcome::ErrorOnly { .. })
            }
        };
        self.conditions.valid()
            && self.success.valid()
            && self.observable_effects.valid()
            && errors_valid
            && self.qualifications.iter().all(Clause::valid)
    }
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Environment {
    NativeLinuxX86_64,
    NoReturnInterposition,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Outcome {
    ByteCount {
        max_success: u32,
        count_parameter: String,
        buffer_parameter: String,
        buffer_access: Access,
    },
    ValueRange {
        min_success: i64,
        max_success: i64,
        meaning: ValueMeaning,
        can_fail: bool,
    },
    NoNormalReturn,
    ReplaceProcessImage,
    ErrorOnly {
        errno: BTreeSet<u16>,
    },
    ForkContinuations,
    ContextualControl {
        mode: ControlMode,
    },
    ProfiledCommands {
        selector: String,
        groups: Vec<CommandGroup>,
        outside_profile: OutsideProfile,
    },
    DedicatedContinuation {
        mode: Continuation,
        availability: Availability,
        evidence: Vec<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum ControlMode {
    CloneWithStackAndTlsConstraints,
    KernelRestartBlock,
    SystemOrNamespaceReboot,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CommandGroup {
    commands: BTreeMap<String, u32>,
    declaration: Declaration,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum OutsideProfile {
    UnsupportedForVerification,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Continuation {
    RestoreSignalContext { trap_implementation_hash: String },
    SharedStackChild,
    ReturnProbeTrampoline,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Availability {
    UnavailableInGenericAdapter,
}

// ADR-059 describes target continuations. The catalog binds the exact
// implementation bytes separately, including any linked interface pins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ContinuationProfile {
    name: &'static str,
    number: u16,
    result: &'static str,
    traps: bool,
}

pub(super) const RESTORER: ContinuationProfile = ContinuationProfile {
    name: "rt_sigreturn", number: 15, result: "Never", traps: true,
};
const CHILD: ContinuationProfile = ContinuationProfile {
    name: "vfork", number: 58, result: "AbiResult", traps: false,
};
const TRAMPOLINE: ContinuationProfile = ContinuationProfile {
    name: "uretprobe", number: 335, result: "NativeContinuation", traps: false,
};

const CONTINUATIONS: &[ContinuationProfile] = &[RESTORER, CHILD, TRAMPOLINE];

pub(super) fn dedicated_continuation(number: u16) -> bool {
    CONTINUATIONS.iter().any(|profile| profile.number == number)
}

impl ContinuationProfile {
    pub(super) fn matches_body(self, body: &str) -> Result<bool> {
        let owner = llmlang_spg::primitive::authority()
            .ok_or_else(|| validation("missing primitive authority for continuation"))?;
        Ok(self.matches_tail(body, &owner.replace('.', "::")))
    }

    fn matches_tail(self, body: &str, owner: &str) -> bool {
        use llmlang_spg::canonical_ast::syscall_adapter::SyscallTail;
        let Ok(tail) = syn::parse_str::<SyscallTail>(body) else { return false };
        tail.number == self.number
            && tail.args.is_empty()
            && tail.main.rsplit_once("::") == Some((owner, "syscall"))
            && match (self.traps, tail.fallback) {
                (true, Some(path)) => path.rsplit_once("::") == Some((owner, "trap")),
                (false, None) => true,
                _ => false,
            }
    }

    fn matches_signature(self, typed: &Value) -> bool {
        typed["result"] == self.result
            && typed["parameters"].as_array().is_some_and(Vec::is_empty)
    }
}

impl Continuation {
    fn profile(&self) -> ContinuationProfile {
        match self {
            Self::RestoreSignalContext { .. } => RESTORER,
            Self::SharedStackChild => CHILD,
            Self::ReturnProbeTrampoline => TRAMPOLINE,
        }
    }

    fn trap(&self) -> Option<&str> {
        match self {
            Self::RestoreSignalContext {
                trap_implementation_hash,
            } => Some(trap_implementation_hash),
            Self::SharedStackChild | Self::ReturnProbeTrampoline => None,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum ValueMeaning {
    ProcessId,
    ParentProcessId,
    ThreadId,
    RealUserId,
    EffectiveUserId,
    RealGroupId,
    EffectiveGroupId,
    KernelNice,
    Status,
    FileDescriptor,
    ByteLength,
    WatchDescriptor,
    EventCount,
    GroupCount,
    PreviousFilesystemId,
    ProtectionKey,
    SchedulerPolicy,
    SchedulerPriority,
    SignalNumber,
    ObjectCount,
    ArrayIndex,
    IpcIdentifier,
    IpcControlValue,
    PersonalityWord,
    Comparison,
    SignedTime,
    ClockState,
    FileOffset,
    ProcessGroupId,
    SessionId,
    RemainingSeconds,
    Umask,
    MappedAddress,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Access {
    ReadableInitialized,
    Writable,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Effect {
    ReadDescriptor,
    WriteDescriptor,
    ModifyUserBuffer,
    ReadUserBuffer,
    MayAdvanceFileOffset,
    ReadProcessIdentity,
    ReadSchedulingPriority,
    MayChangeSchedulingPriority,
    MayCloseDescriptor,
    SynchronizeFile,
    SynchronizeFileData,
    MayChangeFileSize,
    MayChangeFileMode,
    MapMemory,
    UnmapMemory,
    TerminateThread,
    TerminateThreadGroup,
    AllocateDescriptor,
    CreatePipe,
    ChangeFileOffset,
    ReadProcessGroup,
    ChangeProcessGroup,
    ReadSession,
    CreateSession,
    ChangeUmask,
    ChangeAlarm,
    ChangeWorkingDirectory,
    ChangeDirectoryEntry,
    ReadSystemIdentity,
    ShutdownSocket,
    RestoreSignalContext,
    CreateProcess,
    SuspendCallingThread,
    DispatchReturnProbe,
    ReplaceProcessImage,
    ControlDescriptor,
    ControlTerminal,
    ChangeFileOwner,
    ChangeExtendedAttribute,
    ControlSocket,
    ObserveSocket,
    ObserveFileMetadata,
    CreateEventCounter,
    ControlEventSubscription,
    ChangeCredentials,
    ObserveClock,
    ChangeClock,
    ControlTimer,
    ChangeProgramBreak,
    ChangeMemoryProtection,
    ObserveMemoryResidency,
    ChangeMemoryLocking,
    PrefetchFile,
    YieldCpu,
    ObserveResourceUsage,
    ChangeResourceLimits,
    SendSignal,
    ChangeSignalDisposition,
    ChangeSignalMask,
    ChangeSignalStack,
    ObserveSignals,
    ChangeThreadExitAddress,
    ChangeRobustList,
    ObserveRobustList,
    WaitForChild,
    SealMemory,
    ChangeSecurityContext,
    ObserveSecurityContext,
    WaitOnFutex,
    ChangeFutexWaiters,
    ChangeMounts,
    ObserveMounts,
    ControlIpcObject,
    ChangeSystemIdentity,
    ControlAccounting,
    ChangeNamespaces,
    ChangePortPermissions,
    ChangePersonality,
    ObserveProcessResources,
    ChangeProcessMemory,
    ChangeFileTimes,
    ControlSwap,
    ControlMemoryPolicy,
    ControlSystemPower,
    ResumeSyscall,
    ControlKernelModules,
    ControlAsyncIo,
    ControlKernelLog,
    ControlQuota,
    ControlRseq,
    ControlWithCommands,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleFact {
    implementation_hash: String,
    kernel_commit: String,
    assumptions: Vec<Environment>,
    abi_call_sources: Vec<String>,
    abi_error_sources: Vec<String>,
    legacy_builtin_implementations: BTreeMap<String, String>,
    entry: Entry,
}

pub(super) fn validate_rule(predicate: &Value) -> Result<()> {
    let row = predicate.as_object().filter(|fields| fields.len() == 1)
        .and_then(|fields| fields.get("syscall_boundary"))
        .ok_or_else(|| validation("missing syscall boundary fact"))?;
    let fact: RuleFact = serde_json::from_value(row.clone()).map_err(validation)?;
    llmlang_spg::check_hash(&fact.implementation_hash).map_err(validation)?;
    if fact.kernel_commit.len() != 40
        || !fact.kernel_commit.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        || fact.assumptions != [Environment::NativeLinuxX86_64, Environment::NoReturnInterposition]
        || fact.abi_call_sources.is_empty()
        || fact.abi_error_sources.is_empty()
        || !fact.legacy_builtin_implementations.is_empty()
    {
        return Err(validation("invalid syscall ABI or missing source provenance"));
    }
    let valid = match fact.entry {
        Entry::Recorded { outcome, sources, declaration, provided_contract_hash,
            primitive_implementation_hash, .. } => {
            !sources.is_empty() && outcome.valid() && declaration.valid(&outcome)
                && llmlang_spg::check_hash(&provided_contract_hash).is_ok()
                && llmlang_spg::check_hash(&primitive_implementation_hash).is_ok()
        }
        Entry::Revoked { reason } => !reason.trim().is_empty(),
    };
    if !valid {
        return Err(validation("invalid syscall outcome or missing source provenance"));
    }
    Ok(())
}

/// Reconstruct the historical review subject from authenticated rule sets.
/// This identifies evidence only. It cannot authorize a selected provider.
fn reviewed_catalog(packet: &Value, pin: &str) -> Result<(llmlang_spg::Rows, Value)> {
    let rules = serde_json::from_value(packet["contract_rules"].clone())?;
    let catalog = Registry::catalog(&rules)?.ok_or_else(|| validation("missing syscall review rules"))?;
    if packet["status"] != "approved" || packet["digest"] != pin || hash(&catalog)? != pin {
        return Err(validation("reviewed syscall catalog differs from the approved identity"));
    }
    Ok((rules, catalog))
}

fn combined_subject(packet: &Value, pins: &archive::Catalogs) -> Result<(String, String)> {
    let (mut rules, _) = reviewed_catalog(&packet["proposed_catalog"], &pins.transfer)?;
    let (descriptors, _) = reviewed_catalog(&packet["descriptor_catalog"], &pins.descriptor)?;
    for (key, rule) in descriptors {
        if rules.insert(key, rule).is_some() {
            return Err(validation("overlapping descriptor and transfer rules"));
        }
    }
    let catalog = Registry::catalog(&rules)?.ok_or_else(|| validation("missing combined syscall catalog"))?;
    let digest = hash(&catalog)?;
    if digest != pins.io || packet["combined_catalog_digest"] != digest {
        return Err(validation("inconsistent combined syscall review"));
    }
    let registry: Registry = serde_json::from_value(catalog)?;
    Ok((digest, registry.kernel_commit))
}

pub(crate) fn loan_subject() -> Result<(String, String)> {
    let evidence = archive()?;
    combined_subject(&evidence.packets.transfer, &evidence.approval.catalogs)
}

#[test]
fn syscall_contracts_loan_subject_requires_both_catalogs_and_their_union() -> Result<()> {
    let evidence = archive()?;
    let packet = &evidence.packets.transfer;
    let pins = &evidence.approval.catalogs;
    let (digest, kernel) = combined_subject(packet, pins)?;
    assert_eq!(digest, pins.io);
    for key in ["proposed_catalog", "descriptor_catalog"] {
        let mut altered = packet.clone();
        let rows = altered[key]["contract_rules"].as_object_mut().unwrap();
        let rule = rows.values_mut().find(|row| row["kind"] == "syscall_boundary").unwrap();
        let fact = &mut rule["predicate"]["syscall_boundary"];
        assert_eq!(fact["kernel_commit"], kernel);
        fact["kernel_commit"] = json!("0".repeat(40));
        assert!(combined_subject(&altered, pins).is_err());
        let mut altered = packet.clone();
        altered[key]["status"] = json!("candidate");
        assert!(combined_subject(&altered, pins).is_err());
    }
    let mut stale = packet.clone();
    stale["combined_catalog_digest"] = json!(pins.descriptor);
    assert!(combined_subject(&stale, pins).is_err());
    Ok(())
}

impl Registry {
    fn catalog(rules: &llmlang_spg::Rows) -> Result<Option<Value>> {
        let mut header = None;
        let mut wrappers = BTreeMap::new();
        for row in rules.values().filter(|row| row["kind"] == "syscall_boundary") {
            let mut fact = row["predicate"]["syscall_boundary"].as_object()
                .ok_or_else(|| validation("missing syscall boundary fact"))?.clone();
            let implementation: String = serde_json::from_value(fact.remove("implementation_hash")
                .ok_or_else(|| validation("syscall rule has no implementation pin"))?)?;
            let entry = fact.remove("entry").ok_or_else(|| validation("syscall rule has no entry"))?;
            if wrappers.insert(implementation, entry).is_some() {
                return Err(validation("duplicate syscall contract for a wrapper"));
            }
            if header.as_ref().is_some_and(|header| header != &fact) {
                return Err(validation("inconsistent syscall ABI assumptions in package"));
            }
            header.get_or_insert(fact);
        }
        let Some(mut fields) = header else { return Ok(None); };
        fields.insert("schema".into(), json!(SCHEMA));
        fields.insert("wrappers".into(), json!(wrappers));
        Ok(Some(Value::Object(fields)))
    }

    fn from_rules(rules: &llmlang_spg::Rows) -> Result<Option<Self>> {
        let Some(value) = Self::catalog(rules)? else { return Ok(None); };
        if !archive()?.permits_registry(&hash(&value)?) {
            return Err(validation("untrusted package syscall contracts"));
        }
        let registry: Self = serde_json::from_value(value)?;
        if registry.schema != SCHEMA || !registry.legacy_builtin_implementations.is_empty() {
            return Err(validation("syscall contracts require exact primitive identities"));
        }
        Ok(Some(registry))
    }
}

// The approved packets bind the AST-only comparison domain. A current
// publication must first resolve the exact named primitive and import set.
// The comparison identities below never select or admit an implementation.
fn current_builtin(version: &str, implementation: &str, inputs: Option<&str>) -> Result<bool> {
    Ok(version == primitive_version()? && implementation == primitive_implementation()?
        && inputs == Some(obligations::dependent_provider_inputs(version, &json!({}))?.as_str()))
}

pub(super) fn reviewed_edge(edge: &obligations::ResolvedCall) -> Result<Option<obligations::ResolvedCall>> {
    let mut reviewed = edge.clone();
    let Some(binding) = reviewed.binding.as_mut() else { return Ok(None) };
    let expected = archive::reference_for(primitive_owner()?)?;
    if binding.interface.name != expected.qualified_interface
        || binding.interface.interface_hash != expected.required_interface_hash
        || binding.interface.required_contract_hash != expected.required_contract_hash
        || edge.required_contract_hash != expected.required_contract_hash
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
        || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != native::LINUX_X86_64
        || !current_builtin(&binding.interface.version_hash, &edge.callee_impl_hash,
        binding.provider_inputs_hash.as_deref())?
    {
        return Ok(None);
    }
    let reference = archive::historical_reference()?;
    binding.interface.name = reference.qualified_interface;
    binding.interface.interface_hash = reference.required_interface_hash;
    reviewed.callee_impl_hash = archive()?.approval.archived_primitive.implementation.as_str().into();
    binding.interface.version_hash = archive()?.approval.archived_primitive.version.as_str().into();
    binding.provider_inputs_hash = Some(obligations::dependent_provider_inputs(archive()?.approval.archived_primitive.version.as_str(), &json!({}))?);
    Ok(Some(reviewed))
}

fn reviewed_ordinary(
    ordinary: &llmlang_spg::semantic_identity::SemanticFunction,
) -> Result<llmlang_spg::semantic_identity::SemanticFunction> {
    normalized_ordinary(ordinary, primitive_owner()?)
}

fn normalized_ordinary(
    ordinary: &llmlang_spg::semantic_identity::SemanticFunction,
    primitive: &str,
) -> Result<llmlang_spg::semantic_identity::SemanticFunction> {
    ordinary.validate().map_err(validation)?;
    if !ordinary.named_text.as_ref().is_some_and(|text| text.is_ordinary_scoped_syscall()) {
        return Err(validation("expected a named ordinary syscall"));
    }
    let mut body = ordinary.canonical_body.clone();
    let reference = &mut body["body"]["statements"][0]["value"]["reference"];
    if *reference == serde_json::to_value(archive::reference_for(primitive)?)? {
        *reference = serde_json::to_value(archive::historical_reference()?)?;
    }
    llmlang_spg::semantic_identity::SemanticFunction::new(
        &ordinary.function_signature_hash, body,
        &ordinary.provided_contract_hash, &ordinary.arch, &ordinary.os,
    ).map_err(validation)
}

/// Derive the historical obligation separately. The live premise must retain
/// the actual caller, primitive, provider inputs and verification context.
pub(super) fn reviewed_subject(
    ordinary: &llmlang_spg::semantic_identity::SemanticFunction,
    edge: &obligations::ResolvedCall,
    obligation: &Value,
) -> Result<Option<(llmlang_spg::semantic_identity::SemanticFunction, obligations::ResolvedCall, Value)>> {
    let Some(previous) = reviewed_edge(edge)? else { return Ok(None) };
    if ordinary.named_text.is_none()
        || ordinary.canonical_body["body"]["statements"][0]["value"]["reference"]
            != serde_json::to_value(archive::reference_for(primitive_owner()?)?)?
    {
        return Ok(None);
    }
    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let derive = |caller: &str, call: &obligations::ResolvedCall| {
        obligations::compatibility_row(&manifest, caller, &ordinary.provided_contract_hash,
            &call.required_contract_hash, call)
    };
    if &derive(&ordinary.impl_hash, edge)?.1 != obligation {
        return Ok(None);
    }
    let wrapper = reviewed_ordinary(ordinary)?;
    let (_, row) = derive(&wrapper.impl_hash, &previous)?;
    Ok(Some((wrapper, previous, row)))
}

pub(super) fn primitive_reference() -> Result<llmlang_spg::canonical_ast::PackageCall> {
    archive::reference_for(primitive_owner()?)
}

/// Translate only the selected raw operation. The caller and all its
/// operands, result, signature, targets and obligations stay in the live graph.
pub(super) fn comparison_reference(
    live: &llmlang_spg::canonical_ast::PackageCall,
) -> Result<Option<llmlang_spg::canonical_ast::PackageCall>> {
    if live != &archive::reference_for(primitive_owner()?)? {
        return Ok(None);
    }
    Ok(Some(archive::historical_reference()?))
}

/// Match a byte-transfer comparison to its exact reviewed catalog and builtin selection.
pub(super) fn approved_byte_transfer_catalog(
    function: &Value, builtin_version: &str, builtin_implementation: &str,
    provider_inputs_hash: Option<&str>,
) -> Result<Option<&'static str>> {
    use llmlang_spg::semantic_identity::SemanticFunction;
    if function["canonical_body"]["body"]["call"] != serde_json::to_value(archive::reference_for(primitive_owner()?)?)? {
        return Ok(None);
    }
    let key = function["impl_hash"].as_str().ok_or_else(|| validation("missing comparison identity"))?;
    let live = SemanticFunction::from_row(key, function).map_err(validation)?;
    if live.named_text.is_some() {
        return Ok(None);
    }
    let mut body = live.canonical_body;
    body["body"]["call"] = serde_json::to_value(archive::historical_reference()?)?;
    let comparison = SemanticFunction::new(&live.function_signature_hash, body,
        &live.provided_contract_hash, &live.arch, &live.os).map_err(validation)?;
    Ok(approved_byte_transfer(&serde_json::to_value(comparison)?, builtin_version, builtin_implementation, provider_inputs_hash)?
        .map(|reviewed| reviewed.catalog_digest))
}

pub(super) struct ApprovedByteTransfer {
    pub catalog_digest: &'static str,
    pub buffer_name: String,
    pub count_name: String,
    pub requires_writable_buffer: bool,
    pub result: ByteCountResult,
    pub successful_read_prefix: bool,
}

/// Select only a declared role within the requested evidence family.
/// The caller still checks the exact catalog, implementation and primitive.
fn declared_operation(ast: &Value, family: Family) -> Option<(&'static str, u16)> {
    let number = u16::try_from(ast["body"]["number_operand"].as_u64()?).ok()?;
    let (role, declared, _) = declaration(number).ok()?;
    (family == declared).then_some((role, number))
}

/// Recover the exact approved descriptor entry without treating its command cases as unconditional.
pub(super) fn approved_descriptor(
    function: &Value, builtin_version: &str, builtin_implementation: &str,
    provider_inputs_hash: Option<&str>,
) -> Result<Option<(&'static str, Value)>> {
    let Some((operation, number)) = declared_operation(&function["canonical_body"], Family::Descriptor) else {
        return Ok(None);
    };
    if function["canonical_body"]["body"]["call"] != serde_json::to_value(archive::historical_reference()?)?
        || !current_builtin(builtin_version, builtin_implementation, provider_inputs_hash)?
        || native::LINUX_X86_64 != llmlang_spg::target_scope(function).map_err(validation)?
    {
        return Ok(None);
    }
    let review = &archive()?.packets.transfer;
    let packet = &review["descriptor_catalog"];
    let (_, catalog) = reviewed_catalog(packet, &archive()?.approval.catalogs.descriptor)?;
    let candidate = &review["descriptors"][operation];
    let recorded = &catalog["wrappers"][function["impl_hash"].as_str().unwrap_or_default()];
    if candidate["implementation_hash"] == function["impl_hash"]
        && candidate["body_hash"] == function["body_hash"]
        && candidate["signature_hash"] == function["function_signature_hash"]
        && packet["selected_builtin_version"] == archive()?.approval.archived_primitive.version.as_str()
        && packet["selected_builtin_implementation"] == archive()?.approval.archived_primitive.implementation.as_str()
        && recorded["state"] == "recorded" && recorded["syscall"] == operation && recorded["number"] == number
        && recorded["provided_contract_hash"] == function["provided_contract_hash"]
        && recorded["primitive_implementation_hash"] == archive()?.approval.archived_primitive.implementation.as_str()
    {
        return Ok(Some((archive()?.approval.catalogs.descriptor.as_str(), recorded.clone())));
    }
    Ok(None)
}

/// Authorize the exact ordinary lseek correspondence under its isolated premise.
pub(super) fn approved_lseek(
    ordinary: &llmlang_spg::semantic_identity::SemanticFunction,
    comparison: &llmlang_spg::semantic_identity::SemanticFunction,
    edge: &obligations::ResolvedCall,
    obligation: &Value,
) -> Result<Option<(&'static str, Value)>> {
    let Some(binding) = &edge.binding else { return Ok(None) };
    if (ordinary.arch.as_str(), ordinary.os.as_str()) != native::LINUX_X86_64
        || (comparison.arch.as_str(), comparison.os.as_str()) != native::LINUX_X86_64
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
        || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != native::LINUX_X86_64
    {
        return Ok(None);
    }
    let Some((role, declared_number)) = declared_operation(&comparison.canonical_body, Family::Seek) else {
        return Ok(None);
    };
    let review = &archive()?.packets.lseek;
    if review["schema"] != "llmlang-linux-lseek-review/v1"
        || review["status"] != "candidate" || review["target"] != "linux-x86_64"
    {
        return Err(validation("reviewed lseek packet differs from the exact accepted scope"));
    }
    let packet = &review["candidate_catalog"];
    let rules = serde_json::from_value(packet["contract_rules"].clone())?;
    let catalog = Registry::catalog(&rules)?.ok_or_else(|| validation("missing reviewed lseek catalog"))?;
    if packet["status"] != "candidate" || packet["digest"] != archive()?.approval.catalogs.lseek.as_str()
        || hash(&catalog)? != archive()?.approval.catalogs.lseek.as_str()
    {
        return Err(validation("reviewed lseek rule differs from the exact accepted identity"));
    }

    let wrapper = &review["wrapper"];
    for (function, expected) in [(ordinary, &wrapper["ordinary"]), (comparison, &wrapper["comparison"])] {
        if expected["impl_hash"] != function.impl_hash || expected["body_hash"] != function.body_hash
            || expected["canonical_ast"] != function.canonical_body
            || wrapper["signature_hash"] != function.function_signature_hash
            || wrapper["provided_contract_hash"] != function.provided_contract_hash
        {
            return Ok(None);
        }
    }
    let builtin = &review[crate::receipt_fields::PRIMITIVE];
    let provider_inputs = obligations::dependent_provider_inputs(archive()?.approval.archived_primitive.version.as_str(), &json!({}))?;
    if builtin["version_hash"] != archive()?.approval.archived_primitive.version.as_str() || builtin["imports"] != json!({})
        || builtin["provider_inputs_hash"] != provider_inputs
        || binding.provider_inputs_hash.as_deref() != Some(provider_inputs.as_str())
        || builtin["binding"] != serde_json::to_value(&binding.interface)?
        || builtin["impl_hash"] != edge.callee_impl_hash
        || builtin["binding"]["required_contract_hash"] != edge.required_contract_hash
        || &wrapper["ordinary"]["primitive_obligation"] != obligation
    {
        return Ok(None);
    }

    let recorded = &catalog["wrappers"][&comparison.impl_hash];
    let typed = serde_json::from_value::<Entry>(recorded.clone())?;
    if !matches!(typed, Entry::Recorded {
        syscall, number, provided_contract_hash, primitive_implementation_hash,
        outcome: Outcome::ValueRange { min_success: i64::MIN, max_success: i64::MAX,
            meaning: ValueMeaning::FileOffset, can_fail: true }, effects, ..
    } if syscall == role && number == declared_number && provided_contract_hash == ordinary.provided_contract_hash
        && primitive_implementation_hash == edge.callee_impl_hash
        && matches!(effects.as_slice(), [Effect::ChangeFileOffset]))
    {
        return Err(validation("reviewed lseek rule requires all signed words and the shared open-file offset effect"));
    }
    Ok(Some((archive()?.approval.catalogs.lseek.as_str(), json!({
        "historical_rule_hash": review["historical"]["rule"]["ruleHash"],
        "assumptions": catalog["assumptions"],
        "rule": recorded,
    }))))
}

/// Recognize the conditional Linux close effect required by an affine release.
pub(super) fn is_recorded_close_effect(evidence: &Value) -> Result<bool> {
    let entry: Entry = serde_json::from_value(evidence.clone())?;
    Ok(matches!(entry, Entry::Recorded {
        syscall, number, outcome, effects, ..
    } if resource_policy(number, &syscall) == Some(ResourcePolicy::Release) && close_effect(&outcome, &effects)))
}

/// Check the selected command contract and every command the caller needs.
fn descriptor_commands(
    number: u16, role: &str, outcome: &Outcome, effects: &[Effect], required: &[(&str, u32)],
) -> bool {
    let Outcome::ProfiledCommands { groups, .. } = outcome else { return false };
    resource_policy(number, role) == Some(ResourcePolicy::DuplicateByCommand)
        && outcome.matches_operation(role, number)
        && effects.iter().any(|effect| matches!(effect, Effect::ControlDescriptor))
        && required.iter().all(|&(key, value)| {
            groups.iter().any(|group| group.commands.get(key) == Some(&value))
        })
}

const DUPLICATE_CLOEXEC: (&str, u32) = ("F_DUPFD_CLOEXEC", super::native_resource::F_DUPFD_CLOEXEC);

/// Require both approved command cases used by standard-stream acquisition.
pub(super) fn has_stdio_fcntl_cases(evidence: &Value) -> Result<bool> {
    let entry: Entry = serde_json::from_value(evidence.clone())?;
    Ok(matches!(entry, Entry::Recorded { syscall, number, outcome, effects, .. }
        if descriptor_commands(number, &syscall, &outcome, &effects,
            &[DUPLICATE_CLOEXEC, ("F_GETFL", 3)])))
}

/// Recognize the status result and may-close effect shared by both representations.
fn close_effect(outcome: &Outcome, effects: &[Effect]) -> bool {
    matches!(outcome, Outcome::ValueRange {
        min_success: 0, max_success: 0, meaning: ValueMeaning::Status, can_fail: true,
    }) && effects.iter().any(|effect| matches!(effect, Effect::MayCloseDescriptor))
}

/// Recover the byte-count model from the exact authorized registry entry.
pub(super) fn approved_byte_transfer(
    function: &Value, builtin_version: &str, builtin_implementation: &str,
    provider_inputs_hash: Option<&str>,
) -> Result<Option<ApprovedByteTransfer>> {
    let Some((operation, number)) = declared_operation(&function["canonical_body"], Family::Transfer) else {
        return Ok(None);
    };
    if function["canonical_body"]["body"]["call"] != serde_json::to_value(archive::historical_reference()?)?
        || !current_builtin(builtin_version, builtin_implementation, provider_inputs_hash)?
        || native::LINUX_X86_64 != llmlang_spg::target_scope(function).map_err(validation)?
    {
        return Ok(None);
    }
    let review = &archive()?.packets.transfer;
    let (_, registry) = reviewed_catalog(&review["proposed_catalog"], &archive()?.approval.catalogs.transfer)?;
    let candidate = &review["transfers"][operation]["unified_candidate"];
    let recorded = &registry["wrappers"][function["impl_hash"].as_str().unwrap_or_default()];
    let matches = candidate["implementation_hash"] == function["impl_hash"]
        && candidate["body_hash"] == function["body_hash"]
        && candidate["canonical_ast"] == function["canonical_body"]
        && candidate["function_signature_hash"] == function["function_signature_hash"]
        && candidate["provided_contract_hash"] == function["provided_contract_hash"]
        && candidate["selected_builtin_version"] == archive()?.approval.archived_primitive.version.as_str()
        && candidate["selected_builtin_implementation"] == archive()?.approval.archived_primitive.implementation.as_str()
        && recorded["state"] == "recorded"
        && recorded["syscall"] == operation && recorded["number"] == number
        && recorded["provided_contract_hash"] == function["provided_contract_hash"]
        && recorded["primitive_implementation_hash"] == archive()?.approval.archived_primitive.implementation.as_str();
    if !matches {
        return Ok(None);
    }
    let Entry::Recorded { syscall, number, outcome, .. } = serde_json::from_value(recorded.clone())? else {
        return Err(validation("reviewed transfer requires a recorded syscall"));
    };
    let ReturnDomain::ByteCount { result, successful_read } = outcome.return_domain(&syscall, number) else {
        return Err(validation("reviewed transfer requires a byte-count result"));
    };
    let Outcome::ByteCount { buffer_parameter, count_parameter, buffer_access, .. } = outcome else {
        return Err(validation("reviewed transfer requires an exact buffer extent"));
    };
    Ok(Some(ApprovedByteTransfer {
        catalog_digest: archive()?.approval.catalogs.transfer.as_str(),
        buffer_name: buffer_parameter,
        count_name: count_parameter,
        requires_writable_buffer: matches!(buffer_access, Access::Writable),
        result,
        successful_read_prefix: successful_read.is_some(),
    }))
}

#[derive(Default)]
pub(super) struct Catalogs(BTreeMap<String, Arc<Registry>>);

impl Catalogs {
    pub(super) fn insert(&mut self, functions: &llmlang_spg::Rows, rules: &llmlang_spg::Rows) -> Result<()> {
        let Some(registry) = Registry::from_rules(rules)? else { return Ok(()); };
        let registry = Arc::new(registry);
        for implementation in registry.wrappers.keys() {
            if !functions.contains_key(implementation) {
                return Err(validation("syscall contract must pin a local wrapper"));
            }
            // Two selections of one approved catalog can share wrapper implementations.
            self.0.entry(implementation.clone()).or_insert_with(|| registry.clone());
        }
        Ok(())
    }

    fn get(&self, implementation: &str) -> Option<&Registry> {
        self.0.get(implementation).map(Arc::as_ref)
    }
}

pub(super) fn resource_boundary(
    catalogs: &Catalogs,
    package: &Package,
    row: &Value,
    target: native::Target<'_>,
    primitive: &str,
    name: &str,
    operation: super::native_resource::Operation,
) -> Result<()> {
    use super::native_resource::Operation;
    let implementation = row["impl_hash"].as_str().unwrap_or_default();
    let registry = catalogs.get(implementation).ok_or_else(|| validation(format!(
        "resource boundary requires an approved package contract for Linux syscall {name}"
    )))?;
    if target == native::LINUX_X86_64
        && matches!(registry.wrappers.get(implementation), Some(Entry::Recorded {
            syscall, number, provided_contract_hash,
            primitive_implementation_hash, outcome, effects, ..
        }) if syscall == name && native::matches_syscall(package, row, name, *number)?
            && row["provided_contract_hash"] == provided_contract_hash.as_str()
            && primitive_implementation_hash.as_str() == primitive
            && match (operation, resource_policy(*number, syscall)) {
                (Operation::Acquire, Some(ResourcePolicy::DuplicateByCommand)) => {
                    descriptor_commands(*number, syscall, outcome, effects, &[DUPLICATE_CLOEXEC])
                }
                (Operation::Acquire, Some(ResourcePolicy::Allocate)) => matches!(outcome,
                    Outcome::ValueRange { min_success: 0, max_success: 2147483647,
                        meaning: ValueMeaning::FileDescriptor, can_fail: true })
                    && effects.iter().any(|effect| matches!(effect, Effect::AllocateDescriptor)),
                (Operation::Release, Some(ResourcePolicy::Release)) => close_effect(outcome, effects),
                _ => false,
            })
    {
        return Ok(());
    }
    Err(validation(format!(
        "resource boundary requires the exact recorded Linux syscall {name} and raw primitive"
    )))
}

pub(super) fn is_range(predicate: &Value) -> bool {
    predicate
        .as_str()
        .is_some_and(|text| text.starts_with(RANGE))
}

pub(super) fn parse_range(predicate: &Value) -> Result<(i64, i64)> {
    let invalid = || {
        validation("expected abi_result_range(min, max) with ordered signed decimal I64 endpoints")
    };
    let text = predicate.as_str().ok_or_else(invalid)?;
    let (min, max) = text
        .strip_prefix(RANGE)
        .and_then(|text| text.strip_suffix(')'))
        .and_then(|text| text.split_once(", "))
        .ok_or_else(invalid)?;
    let min = min.parse::<i64>().map_err(|_| invalid())?;
    let max = max.parse::<i64>().map_err(|_| invalid())?;
    if min > max || text != format!("{RANGE}{min}, {max})") {
        return Err(invalid());
    }
    Ok((min, max))
}

#[derive(Default)]
pub(super) struct Boundaries<'a> {
    pub rows: Vec<Value>,
    pub missing: Vec<Value>,
    models: BTreeMap<&'a str, ReturnModel>,
}

struct ReturnModel {
    domain: ReturnDomain,
    assumption_hash: String,
}

enum ReturnDomain {
    ByteCount {
        result: ByteCountResult,
        successful_read: Option<ReadFrame>,
    },
    Intervals(Vec<(i64, i64)>),
}

struct ReadFrame {
    buffer_parameter: String,
    count_parameter: String,
}

/// Result values admitted by a registered byte-count operation. Success is
/// between zero and the smaller of the requested extent and the cap.
#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ByteCountResult {
    success_cap: u32,
    errno_range: (i64, i64),
}

impl ByteCountResult {
    fn success_limit(self, requested: Option<u64>) -> u64 {
        let cap = u64::from(self.success_cap);
        requested.unwrap_or(cap).min(cap)
    }

    pub(super) fn ranges(self, requested: Option<u64>) -> [(i64, i64); 2] {
        [self.errno_range, (0, self.success_limit(requested) as i64)]
    }

    /// Return the potentially changed prefix on successful reads only.
    pub(super) fn read_prefix(self, requested: u64, result: i64) -> Option<Range<u64>> {
        let bytes = u64::try_from(result).ok()?;
        (bytes <= self.success_limit(Some(requested))).then_some(0..bytes)
    }
}

/// A dependent result domain attributed to an exact provider and ABI premise.
/// Positions identify the provider's declared parameters.
#[derive(PartialEq, Eq, Serialize)]
pub(super) struct ByteTransferPremise {
    // The report already carries these fields in the selected provider and
    // retained requirement. Keep an independently recovered copy for replay.
    #[serde(skip)]
    pub subject: TransferSubject,
    pub buffer_parameter: usize,
    pub count_parameter: usize,
    pub requires_writable_buffer: bool,
    #[serde(flatten)]
    pub result: ByteCountResult,
    pub successful_read_prefix: bool,
    pub syscall_contract_hash: String,
    pub primitive_contract_hash: String,
    pub primitive_call: PrimitiveCallEvidence,
}

/// Immutable wrapper identity recovered when the ABI premise is resolved.
#[derive(PartialEq, Eq)]
pub(super) struct TransferSubject {
    pub implementation_hash: String,
    pub function_signature_hash: String,
    pub provided_contract_hash: String,
    pub arch: String,
    pub os: String,
}

/// The primitive dependency selected for this provider's byte-count body.
#[derive(Deserialize, PartialEq, Eq, Serialize)]
pub(super) struct PrimitiveCallEvidence {
    pub callee_impl_hash: String,
    pub caller_required_contract_hash: String,
    pub obligation_hash: String,
    pub verification_context_hash: String,
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub builtin_version_hash: Option<String>,
}

/// Resolve the selected wrapper's own ABI premise for diagnostics. Imported
/// catalogs cannot authorize a wrapper in the selected provider.
pub(super) fn selected_transfer_premise(
    server: &super::Server,
    provider: &super::Program,
    implementation: &str,
    target: native::Target<'_>,
) -> Result<Option<ByteTransferPremise>> {
    if target != native::LINUX_X86_64 {
        return Ok(None);
    }
    let mut catalogs = Catalogs::default();
    catalogs.insert(&provider.tables["functions"], &provider.tables["contract_rules"])?;
    if catalogs.get(implementation).is_none()
        || !native::is_syscall_wrapper(&provider.name, &provider.tables["functions"][implementation])
    {
        return Ok(None);
    }
    let mut package = server.combined_package(provider)?;
    let bindings = server.native_catalogs(provider)?;
    let resolved_calls = native::resolved_calls(
        &provider.name, &package, &provider.tables["functions"][implementation], &bindings,
    )?;
    let calls = BTreeMap::from([(implementation.to_owned(), resolved_calls)]);
    let expected = super::obligations::rows(&package, &calls)?;
    let stored = provider.tables["verification_obligations"].iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation)
        .map(|(key, row)| (key.clone(), row.clone()))
        .collect();
    if expected != stored {
        return Err(validation("selected transfer call obligations differ from the provider snapshot"));
    }
    package.tables.insert("verification_obligations".into(), stored);
    let callees = calls[implementation].iter().map(|call| call.callee_impl_hash.as_str()).collect::<Vec<_>>();
    let reachable = std::iter::once(implementation).chain(callees.iter().copied()).collect();
    let edges = BTreeMap::from([(implementation, callees)]);
    let primitives = primitive_contracts::resolve(&package, &reachable, &edges, target)?;
    let wrappers = BTreeSet::from([implementation]);
    resolve(&package, &reachable, &wrappers, &primitives, &catalogs)?
        .byte_transfer_premise(&package, implementation, calls.get(implementation))
}

impl ReturnDomain {
    /// Unknown counts use the registered cap. Errno is independent of count.
    fn ranges(&self, requested: Option<u64>) -> Vec<(i64, i64)> {
        match self {
            Self::ByteCount { result, .. } => result.ranges(requested).to_vec(),
            Self::Intervals(ranges) => ranges.clone(),
        }
    }

    /// Return the potentially changed prefix for a successful read.
    /// Model an errno as having no successful-read frame.
    fn read_prefix(&self, requested: u64, result: i64) -> Option<Range<u64>> {
        let Self::ByteCount { result: domain, successful_read: Some(_), .. } = self else {
            return None;
        };
        domain.read_prefix(requested, result)
    }
}

pub(super) fn resolve<'a>(
    package: &'a Package,
    reachable: &BTreeSet<&'a str>,
    wrappers: &BTreeSet<&str>,
    primitives: &primitive_contracts::Boundaries<'_>,
    catalogs: &Catalogs,
) -> Result<Boundaries<'a>> {
    let target = json!({"arch": "x86_64", "os": "linux"});
    let mut result = Boundaries::default();
    let mut incoming = BTreeMap::<&str, Vec<&Value>>::new();
    let mut outgoing = BTreeMap::<&str, Vec<&Value>>::new();
    for call in package.tables["verification_obligations"].values() {
        if call["kind"] != "call_compatibility" {
            continue;
        }
        if let (Some(caller), Some(callee)) = (
            call["caller_impl_hash"]
                .as_str()
                .filter(|id| reachable.contains(id)),
            call["callee_impl_hash"].as_str(),
        ) {
            if wrappers.contains(callee) {
                incoming.entry(callee).or_default().push(call);
            }
            if wrappers.contains(caller) {
                outgoing.entry(caller).or_default().push(call);
            }
        }
    }
    for &implementation in reachable.iter().filter(|id| wrappers.contains(*id)) {
        let function = &package.tables["functions"][implementation];
        let mut row = json!({
            "kind": "syscall_conformance",
            "implementation_hash": implementation,
            "contract_hash": function["provided_contract_hash"],
            "target": target,
            "calls": incoming.get(implementation).map(Vec::as_slice).unwrap_or_default(),
            "status": "UNSUPPORTED",
        });
        let Some(registry) = catalogs.get(implementation) else {
            row["reason"] = json!("no approved package syscall contract for this wrapper");
            result.missing.push(row.clone());
            result.rows.push(row);
            continue;
        };
        match registry.wrappers.get(implementation) {
            Some(
                entry @ Entry::Recorded {
                    syscall,
                    number,
                    provided_contract_hash,
                    primitive_implementation_hash,
                    outcome,
                    ..
                },
            ) => {
                let calls = outgoing
                    .get(implementation)
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                let pin = |implementation: &str, kind: &str| {
                    primitives.rows.iter().find(|primitive| {
                        primitive["status"] == "ASSUMED"
                            && primitive["primitive"] == kind
                            && primitive["implementation_hash"] == implementation
                            && calls.iter().any(|call| {
                                call["callee_impl_hash"] == primitive["implementation_hash"]
                                    && call["caller_required_contract_hash"]
                                        == primitive["contract_hash"]
                            })
                    })
                };
                let primitive = pin(primitive_implementation_hash, "builtin__syscall");
                let mut auxiliary = None;
                let matching_mode = match outcome {
                    Outcome::DedicatedContinuation { mode, .. } => {
                        let profile = mode.profile();
                        auxiliary = mode.trap().and_then(|trap| pin(trap, "builtin__trap"));
                        outcome.matches_operation(syscall, *number)
                            && profile.matches_body(function["canonical_body"].as_str().unwrap_or_default())?
                            && profile.matches_signature(&package.function_signature(function).map_err(validation)?.typed)
                            && !package.tables["bindings"]
                                .values()
                                .any(|binding| binding["impl_hash"] == implementation)
                            && calls.len() == 1 + usize::from(mode.trap().is_some())
                            && mode.trap().is_none_or(|_| auxiliary.is_some())
                            && primitive.is_some_and(|row| supports_unavailable_mode(row, *number))
                    }
                    _ => {
                        outcome.matches_operation(syscall, *number)
                            && calls.len() == 1
                            && native::matches_syscall(package, function, syscall, *number).unwrap_or(false)
                            && outcome.matches_signature(package, function)?
                    }
                };
                if let Some(primitive) = primitive.filter(|_| {
                    matching_mode
                        && function["provided_contract_hash"] == *provided_contract_hash
                        && function["arch"] == "x86_64"
                        && function["os"] == "linux"
                }) {
                    let mut fact = json!({
                        "kernel_commit": registry.kernel_commit,
                        "assumptions": registry.assumptions,
                        "abi_call": {
                            "word_bits": 64,
                            "number_register": "rax", "result_register": "rax",
                            "argument_registers": ["rdi", "rsi", "rdx", "r10", "r8", "r9"],
                            "clobbered_registers": ["rcx", "r11"],
                            "sources": registry.abi_call_sources,
                        },
                        "abi_error": {
                            "min": ERRNO_WORDS.0, "max": ERRNO_WORDS.1,
                            "sources": registry.abi_error_sources,
                        },
                        "entry": entry,
                    });
                    if let Some(auxiliary) = auxiliary {
                        fact["trap_primitive_contract_hash"] =
                            auxiliary["primitive_contract_hash"].clone();
                    }
                    let domain = outcome.return_domain(syscall, *number);
                    if let ReturnDomain::ByteCount { successful_read: Some(frame), .. } = &domain {
                        fact["successful_buffer_effect"] = json!({
                            "kind": "returned_prefix",
                            "buffer_parameter": frame.buffer_parameter,
                            "count_parameter": frame.count_parameter,
                            "result_min": 0,
                            "result_max_parameter": frame.count_parameter,
                            "remaining_bytes": "unchanged",
                            "sources": fact["entry"]["declaration"]["observable_effects"]["sources"],
                        });
                    }
                    let identity = format!(
                        "sha256:{}",
                        hash(&(
                            SCHEMA,
                            &target,
                            implementation,
                            &primitive["primitive_contract_hash"],
                            &fact,
                        ))?
                    );
                    row["syscall_contract"] = fact;
                    row["syscall_contract_hash"] = json!(identity);
                    row["primitive_contract_hash"] = primitive["primitive_contract_hash"].clone();
                    row["status"] = json!("ASSUMED");
                    if !matches!(&domain, ReturnDomain::Intervals(ranges) if ranges.is_empty()) {
                        result.models.insert(implementation, ReturnModel {
                            domain, assumption_hash: identity,
                        });
                    }
                } else {
                    row["reason"] =
                        json!("recorded syscall contract does not match the resolved ABI boundary");
                }
            }
            Some(Entry::Revoked { reason }) => row["reason"] = json!(reason),
            None => row["reason"] = json!("no recorded syscall contract for this wrapper"),
        }
        if row["status"] == "UNSUPPORTED" {
            result.missing.push(row.clone());
        }
        result.rows.push(row);
    }
    Ok(result)
}

fn supports_unavailable_mode(primitive: &Value, number: u16) -> bool {
    primitive["primitive_contract"]["outcomes"]
        .as_array()
        .is_some_and(|outcomes| {
            outcomes.iter().any(|outcome| {
                outcome["kind"] == "raw_linux_syscall_result"
                    && outcome["continuation_result"] == -38
                    && outcome["continuation_calls"]
                        .as_array()
                        .is_some_and(|calls| {
                            calls
                                .iter()
                                .any(|call| call.as_u64() == Some(u64::from(number)))
                        })
            })
        })
}

impl Outcome {
    fn can_fail(&self) -> bool {
        match self {
            Self::ByteCount { .. }
            | Self::ReplaceProcessImage
            | Self::ForkContinuations
            | Self::ErrorOnly { .. }
            | Self::ProfiledCommands { .. }
            | Self::ContextualControl { .. } => true,
            Self::ValueRange { can_fail, .. } => *can_fail,
            Self::NoNormalReturn => false,
            Self::DedicatedContinuation { mode, .. } => {
                matches!(mode, Continuation::SharedStackChild)
            }
        }
    }

    fn valid(&self) -> bool {
        match self {
            Self::ValueRange {
                min_success,
                max_success,
                ..
            } => min_success <= max_success,
            Self::DedicatedContinuation { evidence, .. } => !evidence.is_empty(),
            Self::ErrorOnly { errno } => {
                !errno.is_empty() && errno.iter().all(|n| (1..=4095).contains(n))
            }
            Self::ProfiledCommands {
                selector, groups, ..
            } => {
                let mut selectors = BTreeSet::new();
                let mut names = BTreeSet::new();
                !selector.is_empty()
                    && !groups.is_empty()
                    && groups.iter().all(|group| {
                        !group.commands.is_empty()
                            && group.declaration.valid(self)
                            && group.commands.iter().all(|(name, value)| {
                                !name.is_empty() && names.insert(name) && selectors.insert(value)
                            })
                    })
            }
            _ => true,
        }
    }

    /// Preserve the dependent request and the successful read frame in the
    /// model built from a checked catalog entry.
    fn return_domain(&self, syscall: &str, number: u16) -> ReturnDomain {
        let ranges = match self {
            Self::ByteCount { max_success, count_parameter, buffer_parameter, buffer_access } => {
                let successful_read = (matches!(buffer_access, Access::Writable)
                    && returned_prefix(number, syscall)).then(|| ReadFrame {
                    buffer_parameter: buffer_parameter.clone(),
                    count_parameter: count_parameter.clone(),
                });
                let result = ByteCountResult { success_cap: *max_success, errno_range: ERRNO_WORDS };
                return ReturnDomain::ByteCount { result, successful_read };
            }
            Self::ValueRange {
                min_success,
                max_success,
                can_fail,
                ..
            } => {
                let mut ranges = vec![(*min_success, *max_success)];
                if *can_fail {
                    ranges.insert(0, ERRNO_WORDS);
                }
                ranges
            }
            Self::ReplaceProcessImage => vec![ERRNO_WORDS],
            Self::ErrorOnly { errno } => errno
                .iter()
                .map(|&errno| {
                    let word = -i64::from(errno);
                    (word, word)
                })
                .collect(),
            Self::ForkContinuations => vec![ERRNO_WORDS, (0, i64::from(i32::MAX))],
            Self::NoNormalReturn
            | Self::DedicatedContinuation { .. }
            | Self::ProfiledCommands { .. }
            | Self::ContextualControl { .. } => Vec::new(),
        };
        ReturnDomain::Intervals(ranges)
    }

    fn matches_signature(&self, package: &Package, function: &Value) -> Result<bool> {
        if let Self::ProfiledCommands { selector, .. } = self {
            let signature = package
                .function_signature(function)
                .map_err(validation)?
                .typed;
            return Ok(signature["parameters"]
                .as_array()
                .is_some_and(|parameters| {
                    parameters.iter().any(|parameter| {
                        parameter["name"] == selector.as_str()
                            && matches!(parameter["type"].as_str(), Some("I32" | "U32" | "I64"))
                    })
                }));
        }
        let Self::ByteCount {
            count_parameter: count,
            buffer_parameter: buffer,
            buffer_access: access,
            ..
        } = self
        else {
            // The resolved raw ABI call already validates the result type.
            return Ok(true);
        };
        let signature = package
            .function_signature(function)
            .map_err(validation)?
            .typed;
        let parameters = signature["parameters"]
            .as_array()
            .ok_or_else(|| validation("missing syscall parameters"))?;
        let buffer_type = match access {
            Access::ReadableInitialized => format!("ReadBuffer<{count}>"),
            Access::Writable => format!("WriteBuffer<{count}>"),
        };
        let count_type = match signature["result"].as_str() {
            Some("AbiResult") => "Usize",
            Some("I64") => "USize",
            _ => return Ok(false),
        };
        Ok(parameters
            .iter()
            .any(|param| param["name"] == count.as_str() && param["type"] == count_type)
            && parameters
                .iter()
                .any(|param| param["name"] == buffer.as_str() && param["type"] == buffer_type))
    }
}

pub(super) fn records_call_from(boundary: &Value, caller: &str) -> bool {
    boundary["calls"].as_array().is_some_and(|calls| calls.iter().any(|call| {
        call["caller_impl_hash"] == caller
            && call["callee_impl_hash"] == boundary["implementation_hash"]
            && call["caller_required_contract_hash"] == boundary["contract_hash"]
    }))
}

pub(super) fn attach(boundaries: &[Value], reply: &mut Value, checks: &[Value]) {
    if checks.iter().any(|check| check.get("public_forward").is_some())
        && matches!(reply["report"]["status"].as_str(), Some("VERIFIED" | "NO_OBLIGATIONS")) {
        reply["report"]["status"] = json!("PARTIALLY_VERIFIED");
    }
    if checks.iter().any(|check| check["status"] == "REJECTED") {
        reply["ok"] = json!(false);
        reply["message"] = if checks.iter().any(|check| {
            check["status"] == "REJECTED" && super::read_prefix::operand(check).is_some()
        }) {
            json!("a read writes outside its returned prefix")
        } else {
            json!("a syscall outcome domain violates a required contract")
        };
        reply["report"]["status"] = json!("REJECTED");
    }
    if !boundaries.is_empty() {
        reply["report"]["syscall_boundaries"] = json!(boundaries);
    }
    if !checks.is_empty() {
        reply["report"]["syscall_checks"] = json!(checks);
    }
}

impl Boundaries<'_> {
    /// Recover the exact signature positions from an already checked
    /// byte-count model. The ABI assumption remains an open premise.
    fn byte_transfer_premise(
        &self, package: &Package, implementation: &str,
        resolved_calls: Option<&BTreeSet<obligations::ResolvedCall>>,
    ) -> Result<Option<ByteTransferPremise>> {
        let Some(model) = self.models.get(implementation) else { return Ok(None) };
        let ReturnDomain::ByteCount { result, successful_read } = &model.domain else { return Ok(None) };
        let Some(row) = self.rows.iter().find(|row| {
            row["implementation_hash"] == implementation && row["status"] == "ASSUMED"
                && row["syscall_contract_hash"] == model.assumption_hash
        }) else { return Ok(None) };
        let entry: Entry = serde_json::from_value(row["syscall_contract"]["entry"].clone())?;
        let Entry::Recorded {
            outcome: Outcome::ByteCount { buffer_parameter, count_parameter, buffer_access, .. },
            provided_contract_hash, ..
        } = entry else {
            return Err(validation("resolved transfer premise is missing its exact byte-count entry"));
        };
        let function = &package.tables["functions"][implementation];
        if function["provided_contract_hash"] != provided_contract_hash {
            return Err(validation("resolved transfer premise has a different provider contract"));
        }
        let signature = package.function_signature(function).map_err(validation)?;
        let (arch, os) = llmlang_spg::target_scope(function).map_err(validation)?;
        let function_signature_hash = function["function_signature_hash"].as_str()
            .ok_or_else(|| validation("missing selected transfer signature identity"))?;
        let parameters = signature.typed["parameters"].as_array()
            .ok_or_else(|| validation("missing byte-transfer prototype parameters"))?;
        let position = |name: &str| parameters.iter()
            .position(|parameter| parameter["name"] == name)
            .ok_or_else(|| validation(format!("missing byte-transfer parameter {name}")));
        // Boundary resolution already checked the single outgoing call and
        // its primitive assumption for this byte-count model.
        let mut outgoing = package.tables["verification_obligations"].values()
            .filter(|row| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation);
        let (Some(call), None) = (outgoing.next(), outgoing.next()) else {
            return Err(validation("resolved byte transfer requires one primitive call"));
        };
        let mut primitive_call: PrimitiveCallEvidence = serde_json::from_value(call.clone())?;
        let mut selected_inputs = None;
        if let Some(calls) = resolved_calls {
            let mut ordered = calls.iter();
            let (Some(resolved), None) = (ordered.next(), ordered.next()) else {
                return Err(validation("byte transfer requires one selected primitive"));
            };
            let expected = obligations::rows(package, &BTreeMap::from([(implementation.into(), calls.clone())]))?;
            if expected.get(&primitive_call.obligation_hash) != Some(call) {
                return Err(validation("selected primitive binding differs from the transfer obligation"));
            }
            if let Some(binding) = &resolved.binding {
                if reviewed_edge(resolved)?.is_none() {
                    return Err(validation("byte transfer requires the builtin syscall interface"));
                }
                primitive_call.builtin_version_hash = Some(binding.interface.version_hash.clone());
                selected_inputs = binding.provider_inputs_hash.as_deref();
            }
        }
        if package.is_unified_profile() {
            let version = primitive_call.builtin_version_hash.as_deref()
                .ok_or_else(|| validation("unified byte transfer requires an exact builtin version"))?;
            if approved_byte_transfer_catalog(function, version, &primitive_call.callee_impl_hash, selected_inputs)?.is_none() {
                return Err(validation("unified byte transfer differs from the reviewed provider and builtin selection"));
            }
        }
        Ok(Some(ByteTransferPremise {
            subject: TransferSubject {
                implementation_hash: implementation.into(),
                function_signature_hash: function_signature_hash.into(),
                provided_contract_hash,
                arch: arch.into(),
                os: os.into(),
            },
            buffer_parameter: position(&buffer_parameter)?,
            count_parameter: position(&count_parameter)?,
            requires_writable_buffer: matches!(buffer_access, Access::Writable),
            result: *result,
            successful_read_prefix: successful_read.is_some(),
            syscall_contract_hash: model.assumption_hash.clone(),
            primitive_contract_hash: row["primitive_contract_hash"].as_str()
                .ok_or_else(|| validation("missing transfer primitive assumption"))?.into(),
            primitive_call,
        }))
    }

    pub(super) fn read_prefix_assumption(&self, caller: &str) -> Option<&Value> {
        self.rows.iter().find(|row| {
            if row["status"] != "ASSUMED" || !records_call_from(row, caller) {
                return false;
            }
            row["implementation_hash"].as_str().and_then(|id| self.models.get(id))
                .is_some_and(|model| {
                    row["syscall_contract_hash"] == model.assumption_hash
                        && matches!(model.domain, ReturnDomain::ByteCount { successful_read: Some(_), .. })
                })
        })
    }

    /// Check whether the registered read permits the witness result and
    /// preserves the indicated in-bounds destination byte.
    pub(super) fn read_preserves_byte(
        &self, implementation: &str, requested: u64, result: i64, index: u64,
    ) -> bool {
        self.models.get(implementation)
            .and_then(|model| model.domain.read_prefix(requested, result))
            .is_some_and(|changed| index < requested && !changed.contains(&index))
    }

    // This establishes implication between closed intervals under the recorded
    // assumption, without proving the Linux implementation or a caller body.
    pub(super) fn check(
        &self,
        implementation: &str,
        rules: &[&Value],
        check: &Value,
    ) -> Result<Option<Value>> {
        let Some(model) = self.models.get(implementation) else {
            return Ok(None);
        };
        if rules.is_empty()
            || !rules
                .iter()
                .all(|rule| rule["kind"] == "ensures" && is_range(&rule["predicate"]))
        {
            return Ok(None);
        }
        let mut evidence = check.clone();
        evidence["implementation_hash"] = json!(implementation);
        evidence["syscall_contract_hash"] = json!(model.assumption_hash);
        evidence["status"] = json!("PROVED_UNDER_ASSUMPTION");
        let ranges = model.domain.ranges(None);
        for rule in rules {
            let (lower, upper) = parse_range(&rule["predicate"])?;
            let witness = ranges.iter().find_map(|&(min, max)| {
                if min < lower {
                    Some((lower - 1).min(max))
                } else if max > upper {
                    Some((upper + 1).max(min))
                } else {
                    None
                }
            });
            if let Some(result) = witness {
                evidence["status"] = json!("REJECTED");
                evidence["rule_hash"] = rule["rule_hash"].clone();
                evidence["counterexample"] = json!({"result": result});
                break;
            }
        }
        Ok(Some(evidence))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuation_checks_the_complete_tail_and_nullary_signature() {
        let owner = "custom::provider";
        for (profile, source, result) in [
            (RESTORER, "{ custom::provider::syscall(15); custom::provider::trap() }", "Never"),
            (CHILD, "{ custom::provider::syscall(58) }", "AbiResult"),
            (TRAMPOLINE, "{ custom::provider::syscall(335) }", "NativeContinuation"),
        ] {
            assert!(profile.matches_tail(source, owner));
            assert!(!profile.matches_tail(source, "provider"));
            assert!(!profile.matches_tail(&format!("{source} extra()"), owner));
            assert!(profile.matches_signature(&json!({"parameters": [], "result": result})));
            assert!(!profile.matches_signature(&json!({"parameters": [{"name":"n","type":"U64"}], "result": result})));
            assert!(!profile.matches_signature(&json!({"parameters": [], "result":"U64"})));
        }
        for source in [
            "{ p::syscall(15) }", "{ p::syscall(15); q::trap() }",
            "{ p::syscall(15); p::other() }", "{ p::syscall(15); p::trap(n) }",
            "{ p::syscall(15, n); p::trap() }", "{ p::other(15); p::trap() }",
            "{ p::syscall(58); p::trap() }", "{ p::syscall(58); q::trap() }",
            "{ p::syscall(58, x) }", "{ p::syscall(335u16) }",
        ] {
            for profile in [RESTORER, CHILD, TRAMPOLINE] {
                assert!(!profile.matches_tail(source, "p"), "{source}");
            }
        }
    }

    #[test]
    fn success_frame_requires_matching_catalog_role_number_and_access() {
        let domain = |role, number, access| Outcome::ByteCount {
            max_success: 16, count_parameter: "available".into(),
            buffer_parameter: "storage".into(), buffer_access: access,
        }.return_domain(role, number);
        let input = domain("read", 0, Access::Writable);
        assert_eq!(input.read_prefix(7, 4), Some(0..4));
        assert_eq!(input.read_prefix(7, 8), None);
        assert_eq!(input.read_prefix(7, -1), None);
        for other in [
            domain("read", 0, Access::ReadableInitialized),
            domain("write", 0, Access::Writable),
            domain("read", 1, Access::Writable),
            domain("write", 1, Access::Writable),
            domain("unknown", 932, Access::Writable),
        ] {
            assert_eq!(other.read_prefix(7, 4), None);
        }
    }

    #[test]
    fn review_selection_checks_family_and_exact_unsigned_number() {
        let ast = |number: Value| json!({"body": {"number_operand": number}});
        for (number, role, family) in [
            (257, "openat", Family::Descriptor),
            (8, "lseek", Family::Seek),
            (5, "fstat", Family::Metadata),
            (0, "read", Family::Transfer),
        ] {
            let body = ast(json!(number));
            assert_eq!(declared_operation(&body, family), Some((role, number)));
            for other in [Family::Descriptor, Family::Metadata, Family::Transfer, Family::Scalar, Family::Seek] {
                if other != family {
                    assert!(declared_operation(&body, other).is_none());
                }
            }
        }
        for invalid in [json!(-1), json!(65536), json!("0"), json!(0.5), Value::Null] {
            assert!(declared_operation(&ast(invalid), Family::Transfer).is_none());
        }
    }

    #[test]
    fn rejects_primitive_aliases_even_when_both_pins_are_well_formed() -> Result<()> {
        let catalog = &archive()?.packets.transfer["descriptor_catalog"]["contract_rules"];
        let rules = serde_json::from_value(catalog.clone())?;
        assert!(Registry::from_rules(&rules)?.is_some());
        let mut predicate = rules.values().next().unwrap()["predicate"].clone();
        validate_rule(&predicate)?;
        predicate["syscall_boundary"]["legacy_builtin_implementations"] =
            json!({("ab".repeat(32)): "cd".repeat(32)});
        assert!(validate_rule(&predicate).is_err());
        Ok(())
    }

    #[test]
    fn accepts_only_the_exact_ordinary_lseek_provider_and_edge() -> Result<()> {
        use llmlang_spg::semantic_identity::SemanticFunction;

        let packet = &archive()?.packets.lseek;
        let wrapper = &packet["wrapper"];
        let make = |key: &str| SemanticFunction::new(
            wrapper["signature_hash"].as_str().unwrap(), wrapper[key]["canonical_ast"].clone(),
            wrapper["provided_contract_hash"].as_str().unwrap(), "x86_64", "linux",
        ).map_err(validation);
        let ordinary = make("ordinary")?;
        let comparison = make("comparison")?;
        let builtin = &packet[crate::receipt_fields::PRIMITIVE];
        let field = |name: &str| builtin["binding"][name].as_str().unwrap().to_owned();
        let edge = obligations::ResolvedCall {
            callee_impl_hash: builtin["impl_hash"].as_str().unwrap().into(),
            required_contract_hash: field("required_contract_hash"),
            binding: Some(obligations::ResolvedBinding {
                target_arch: "x86_64".into(), target_os: "linux".into(),
                binding_arch: "x86_64".into(), binding_os: "linux".into(),
                interface: native::InterfacePin {
                    name: field("name"), version_hash: field("version_hash"), interface_hash: field("interface_hash"),
                    required_contract_hash: field("required_contract_hash"),
                },
                provider_inputs_hash: Some(builtin["provider_inputs_hash"].as_str().unwrap().into()),
            }),
        };
        let obligation = &wrapper["ordinary"]["primitive_obligation"];
        let (digest, evidence) = approved_lseek(&ordinary, &comparison, &edge, obligation)?.unwrap();
        assert_eq!(digest, archive()?.approval.catalogs.lseek.as_str());
        assert_eq!(evidence["rule"]["outcome"]["min_success"], i64::MIN);
        assert_eq!(evidence["rule"]["outcome"]["max_success"], i64::MAX);
        assert_eq!(evidence["rule"]["effects"], json!(["change_file_offset"]));
        let rules = serde_json::from_value(packet["candidate_catalog"]["contract_rules"].clone())?;
        assert!(Registry::from_rules(&rules).is_err());

        let substituted = "a3".repeat(32);
        for field in ["implementation", "version", "imports", "interface", "binding"] {
            let mut changed = edge.clone();
            let binding = changed.binding.as_mut().unwrap();
            match field {
                "implementation" => changed.callee_impl_hash = substituted.clone(),
                "version" => binding.interface.version_hash = substituted.clone(),
                "imports" => binding.provider_inputs_hash = Some(substituted.clone()),
                "interface" => binding.interface.interface_hash = substituted.clone(),
                _ => binding.binding_arch = "aarch64".into(),
            }
            assert!(approved_lseek(&ordinary, &comparison, &changed, obligation)?.is_none(), "accepted {field}");
        }
        let mut changed = ordinary.clone();
        changed.provided_contract_hash = substituted.clone();
        assert!(approved_lseek(&changed, &comparison, &edge, obligation)?.is_none());
        let mut changed = comparison.clone();
        changed.body_hash = substituted.clone();
        assert!(approved_lseek(&ordinary, &changed, &edge, obligation)?.is_none());
        let mut changed = obligation.clone();
        changed["verification_context_hash"] = json!(substituted);
        assert!(approved_lseek(&ordinary, &comparison, &edge, &changed)?.is_none());
        Ok(())
    }
}
