//! Scoped result domains for exact Linux syscall wrappers.
pub(super) mod metadata;
#[cfg(test)]
pub(crate) mod projection;

use super::{hash, native, obligations, primitive_contracts, validation, BTreeMap, BTreeSet, Package, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::ops::Range;
use std::sync::Arc;

const SCHEMA: &str = "llmlang-linux-syscall-contracts/v3";
// Owner-approved Linux x86-64 transfer and descriptor assumptions in PR #1069.
// See draft/reports/implementation-073-075-linux-transfer-review.md.
const UNIFIED_TRANSFER_CATALOG: &str = "0d395dec669cc85e2b8cad35177340c53a4eb21149cffe29924253d5d04b8652";
const UNIFIED_DESCRIPTOR_CATALOG: &str = "1f16d13be3423b745dc8c413725f4d5fdde788346f16605c20f75fb2ea1fb1c7";
const UNIFIED_IO_CATALOG: &str = "269d4ad89de945f181888db1cfa0b006ea045d2048fa04b3c4fc814978606998";
const UNIFIED_IO_BUILTIN_VERSION: &str = "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc";
// Exact lseek acceptance for the ordinary Linux wrapper. The reproducible
// packet remains a candidate and does not extend general catalog loading.
const UNIFIED_LSEEK_REVIEW: &str = "775062d446d93a654b499b455e844340b573ee70e2702b7d13257414f37952d4";
const UNIFIED_LSEEK_CATALOG: &str = "887fc5befc0070e56980a957a80843bf77676b2c44995979b13f481feb8736fc";
const TRUSTED_CATALOGS: &[&str] = &[
    "83cc4698bcb6d70cb5e9d2392e4235a07fbb275f1e264e82de9470f0ff0fcb04",
    // Binding version 40 adds the corrected native clone wrapper and its boundary.
    "bbcd8f55db79a1bcfe9d238969f7ffac1be3c322f526218b94191713ef217de6",
    UNIFIED_TRANSFER_CATALOG,
    UNIFIED_DESCRIPTOR_CATALOG,
    UNIFIED_IO_CATALOG,
];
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
    #[serde(default)]
    legacy_builtin_implementations: BTreeMap<String, String>,
    wrappers: BTreeMap<String, Entry>,
}

impl Registry {
    fn matches_builtin(&self, current: &str, resolved: &str) -> bool {
        current == resolved
            || self.legacy_builtin_implementations.get(current).is_some_and(|legacy| legacy == resolved)
    }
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

#[derive(Deserialize, Serialize)]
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

impl Continuation {
    fn profile(&self) -> (&'static str, u16, &'static str, &'static str) {
        match self {
            Self::RestoreSignalContext { .. } => (
                "rt_sigreturn",
                15,
                "Never",
                "{\n    builtin::syscall(15); builtin::trap()\n}",
            ),
            Self::SharedStackChild => ("vfork", 58, "AbiResult", "{\n    builtin::syscall(58)\n}"),
            Self::ReturnProbeTrampoline => (
                "uretprobe",
                335,
                "NativeContinuation",
                "{\n    builtin::syscall(335)\n}",
            ),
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
        || fact.legacy_builtin_implementations.iter().any(|(current, legacy)| {
            llmlang_spg::check_hash(current).is_err() || llmlang_spg::check_hash(legacy).is_err()
        })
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

/// PF-5: a trusted catalog commits to exact wrapper identities. Legacy
/// builtin pin translations also cannot be carried across an ImplHash change.
pub(super) fn migration_literal(rules: &llmlang_spg::Rows) -> Result<Option<String>> {
    let Some(value) = Registry::catalog(rules)? else { return Ok(None); };
    let digest = hash(&value)?;
    if TRUSTED_CATALOGS.contains(&digest.as_str()) {
        return Ok(Some(format!("syscall catalog {digest}")));
    }
    Ok(value["legacy_builtin_implementations"].as_object()
        .and_then(|pins| pins.iter().next())
        .map(|(current, legacy)| format!("legacy builtin {current} to {legacy}")))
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
        if !TRUSTED_CATALOGS.contains(&hash(&value)?.as_str()) {
            return Err(validation("untrusted package syscall contracts"));
        }
        let registry: Self = serde_json::from_value(value)?;
        debug_assert_eq!(registry.schema, SCHEMA);
        Ok(Some(registry))
    }
}

/// Match a byte-transfer comparison to its exact reviewed catalog and builtin selection.
pub(super) fn approved_byte_transfer_catalog(
    function: &Value, builtin_version: &str, builtin_implementation: &str,
    provider_inputs_hash: Option<&str>,
) -> Result<Option<&'static str>> {
    Ok(approved_byte_transfer(function, builtin_version, builtin_implementation, provider_inputs_hash)?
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

/// Recover the exact approved descriptor entry without treating its command cases as unconditional.
pub(super) fn approved_descriptor(
    function: &Value, builtin_version: &str, builtin_implementation: &str,
    provider_inputs_hash: Option<&str>,
) -> Result<Option<(&'static str, Value)>> {
    let operation = match function["canonical_body"]["body"]["number_operand"].as_u64() {
        Some(2) => "open",
        Some(3) => "close",
        // These names enable lookup only. The pinned approved packet below
        // has no matching entry for any of the five descriptor proposals.
        Some(32) => "dup",
        Some(74) => "fsync",
        Some(77) => "ftruncate",
        Some(91) => "fchmod",
        Some(292) => "dup3",
        Some(72) => "fcntl",
        Some(257) => "openat",
        _ => return Ok(None),
    };
    if builtin_version != UNIFIED_IO_BUILTIN_VERSION
        || native::LINUX_X86_64 != llmlang_spg::target_scope(function).map_err(validation)?
        || provider_inputs_hash != Some(obligations::dependent_provider_inputs(builtin_version, &json!({}))?.as_str())
    {
        return Ok(None);
    }
    let review: Value = serde_json::from_str(include_str!("../../reports/implementation-073-075-linux-transfer-review.json"))?;
    let packet = &review["descriptor_catalog"];
    let rules = serde_json::from_value(packet["contract_rules"].clone())?;
    let catalog = Registry::catalog(&rules)?.ok_or_else(|| validation("missing reviewed descriptor catalog"))?;
    if packet["status"] != "approved" || packet["digest"] != UNIFIED_DESCRIPTOR_CATALOG
        || hash(&catalog)? != UNIFIED_DESCRIPTOR_CATALOG
    {
        return Err(validation("reviewed descriptor catalog differs from the approved identity"));
    }
    let candidate = &review["descriptors"][operation];
    let recorded = &catalog["wrappers"][function["impl_hash"].as_str().unwrap_or_default()];
    if candidate["implementation_hash"] == function["impl_hash"]
        && candidate["body_hash"] == function["body_hash"]
        && candidate["signature_hash"] == function["function_signature_hash"]
        && packet["selected_builtin_version"] == builtin_version
        && packet["selected_builtin_implementation"] == builtin_implementation
        && recorded["state"] == "recorded" && recorded["syscall"] == operation
        && recorded["provided_contract_hash"] == function["provided_contract_hash"]
        && recorded["primitive_implementation_hash"] == builtin_implementation
    {
        return Ok(Some((UNIFIED_DESCRIPTOR_CATALOG, recorded.clone())));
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
    let review: Value = serde_json::from_str(include_str!("../../reports/implementation-073-075-linux-lseek-review.json"))?;
    if hash(&review)? != UNIFIED_LSEEK_REVIEW || review["schema"] != "llmlang-linux-lseek-review/v1"
        || review["status"] != "candidate" || review["target"] != "linux-x86_64"
    {
        return Err(validation("reviewed lseek packet differs from the exact accepted scope"));
    }
    let packet = &review["candidate_catalog"];
    let rules = serde_json::from_value(packet["contract_rules"].clone())?;
    let catalog = Registry::catalog(&rules)?.ok_or_else(|| validation("missing reviewed lseek catalog"))?;
    if packet["status"] != "candidate" || packet["digest"] != UNIFIED_LSEEK_CATALOG
        || hash(&catalog)? != UNIFIED_LSEEK_CATALOG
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
    let builtin = &review["builtin"];
    let provider_inputs = obligations::dependent_provider_inputs(UNIFIED_IO_BUILTIN_VERSION, &json!({}))?;
    if builtin["version_hash"] != UNIFIED_IO_BUILTIN_VERSION || builtin["imports"] != json!({})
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
        syscall, number: 8, provided_contract_hash, primitive_implementation_hash,
        outcome: Outcome::ValueRange { min_success: i64::MIN, max_success: i64::MAX,
            meaning: ValueMeaning::FileOffset, can_fail: true }, effects, ..
    } if syscall == "lseek" && provided_contract_hash == ordinary.provided_contract_hash
        && primitive_implementation_hash == edge.callee_impl_hash
        && matches!(effects.as_slice(), [Effect::ChangeFileOffset]))
    {
        return Err(validation("reviewed lseek rule requires all signed words and the shared open-file offset effect"));
    }
    Ok(Some((UNIFIED_LSEEK_CATALOG, json!({
        "historical_rule_hash": review["historical"]["rule"]["ruleHash"],
        "assumptions": catalog["assumptions"],
        "rule": recorded,
    }))))
}

/// Recognize the conditional Linux close effect required by an affine release.
pub(super) fn is_recorded_close_effect(evidence: &Value) -> Result<bool> {
    let entry: Entry = serde_json::from_value(evidence.clone())?;
    Ok(matches!(entry, Entry::Recorded {
        syscall, number: 3, outcome, effects, ..
    } if syscall == "close" && close_effect(&outcome, &effects)))
}

/// Require both approved command cases used by standard-stream acquisition.
pub(super) fn has_stdio_fcntl_cases(evidence: &Value) -> Result<bool> {
    let entry: Entry = serde_json::from_value(evidence.clone())?;
    Ok(matches!(entry, Entry::Recorded {
        syscall, number: 72, outcome: Outcome::ProfiledCommands { selector, groups, .. }, effects, ..
    } if syscall == "fcntl" && selector == "cmd"
        && effects.iter().any(|effect| matches!(effect, Effect::ControlDescriptor))
        && groups.iter().any(|group| group.commands.get("F_DUPFD_CLOEXEC") == Some(&super::native_resource::F_DUPFD_CLOEXEC))
        && groups.iter().any(|group| group.commands.get("F_GETFL") == Some(&3))))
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
    let operation = match function["canonical_body"]["body"]["number_operand"].as_u64() {
        Some(0) => "read",
        Some(1) => "write",
        _ => return Ok(None),
    };
    if builtin_version != UNIFIED_IO_BUILTIN_VERSION
        || native::LINUX_X86_64 != llmlang_spg::target_scope(function).map_err(validation)?
    {
        return Ok(None);
    }
    let reviewed_inputs = obligations::dependent_provider_inputs(builtin_version, &json!({}))?;
    if provider_inputs_hash != Some(reviewed_inputs.as_str()) {
        return Ok(None);
    }
    let review: Value = serde_json::from_str(include_str!("../../reports/implementation-073-075-linux-transfer-review.json"))?;
    let catalog = &review["proposed_catalog"];
    let rules = serde_json::from_value(catalog["contract_rules"].clone())?;
    let Some(registry) = Registry::catalog(&rules)? else { return Err(validation("missing reviewed transfer catalog")) };
    if catalog["status"] != "approved" || catalog["digest"] != UNIFIED_TRANSFER_CATALOG
        || hash(&registry)? != UNIFIED_TRANSFER_CATALOG
    {
        return Err(validation("reviewed transfer catalog differs from the approved identity"));
    }
    let candidate = &review["transfers"][operation]["unified_candidate"];
    let recorded = &registry["wrappers"][function["impl_hash"].as_str().unwrap_or_default()];
    let matches = candidate["implementation_hash"] == function["impl_hash"]
        && candidate["body_hash"] == function["body_hash"]
        && candidate["canonical_ast"] == function["canonical_body"]
        && candidate["function_signature_hash"] == function["function_signature_hash"]
        && candidate["provided_contract_hash"] == function["provided_contract_hash"]
        && candidate["selected_builtin_version"] == builtin_version
        && candidate["selected_builtin_implementation"] == builtin_implementation
        && recorded["state"] == "recorded"
        && recorded["syscall"] == operation
        && recorded["provided_contract_hash"] == function["provided_contract_hash"]
        && recorded["primitive_implementation_hash"] == builtin_implementation;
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
        catalog_digest: UNIFIED_TRANSFER_CATALOG,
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

// This recognizes only the kernel operations used by the private prepared
// worker allocator. It does not admit a source-level resource acquisition.
#[cfg(test)]
#[derive(Clone, Copy)]
pub(super) enum WorkerMappingCall {
    Map,
    Protect,
    Unmap,
}

#[cfg(test)]
impl WorkerMappingCall {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Map => "mmap",
            Self::Protect => "mprotect",
            Self::Unmap => "munmap",
        }
    }
}

#[cfg(test)]
pub(super) fn worker_mapping_call_identity(
    package: &Package,
    bindings: &native::CallBindings,
    call: &super::obligations::ResolvedCall,
    role: WorkerMappingCall,
    target: native::Target<'_>,
) -> Result<Option<String>> {
    let (number, effect, meaning) = match role {
        WorkerMappingCall::Map => (9, Effect::MapMemory, ValueMeaning::MappedAddress),
        WorkerMappingCall::Protect => (10, Effect::ChangeMemoryProtection, ValueMeaning::Status),
        WorkerMappingCall::Unmap => (11, Effect::UnmapMemory, ValueMeaning::Status),
    };
    let name = role.name();
    let functions = &package.tables["functions"];
    let implementation = &call.callee_impl_hash;
    let (Some(row), Some(scope)) = (functions.get(implementation), &call.binding)
        else { return Ok(None) };
    let Some(binding) = bindings.interfaces.get(implementation)
        .and_then(|catalog| catalog.get(&format!("syscalls.{name}")))
        else { return Ok(None) };
    if target != native::LINUX_X86_64 || llmlang_spg::target_scope(row).map_err(validation)? != target
        || (scope.target_arch.as_str(), scope.target_os.as_str()) != target
        || scope.interface != binding.pin
        || call.required_contract_hash != scope.interface.required_contract_hash
        || row["provided_contract_hash"] != call.required_contract_hash.as_str()
        || !native::matches_syscall(package, row, name, number)?
    {
        return Ok(None);
    }
    let Ok(((arch, os), selected)) = binding.select(target, functions) else { return Ok(None) };
    if selected != implementation || (arch, os) != (scope.binding_arch.as_str(), scope.binding_os.as_str()) {
        return Ok(None);
    }
    let Some(registry) = bindings.syscall_contracts.get(implementation) else { return Ok(None) };
    let Some(entry @ Entry::Recorded {
        syscall, number: recorded, provided_contract_hash, primitive_implementation_hash,
        outcome: Outcome::ValueRange { min_success: 0, max_success, meaning: recorded_meaning, can_fail: true },
        effects, ..
    }) = registry.wrappers.get(implementation) else { return Ok(None) };
    if syscall != name || *recorded != number || provided_contract_hash != &call.required_contract_hash
        || !matches!((recorded_meaning, meaning, *max_success),
            (ValueMeaning::MappedAddress, ValueMeaning::MappedAddress, 72057594037927935)
            | (ValueMeaning::Status, ValueMeaning::Status, 0))
        || effects.len() != 1 || std::mem::discriminant(&effects[0]) != std::mem::discriminant(&effect)
    {
        return Ok(None);
    }
    let raw = native::resolved_calls("syscalls", package, row, bindings)?;
    if raw.len() != 1 || !raw.first().is_some_and(|pin| {
        registry.matches_builtin(primitive_implementation_hash, &pin.callee_impl_hash)
    }) {
        return Ok(None);
    }
    Ok(Some(hash(&("llmlang-private-worker-mapping-call/v1", target, call, raw, entry,
        &registry.kernel_commit))?))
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
    let number = match (operation, name) {
        (Operation::Acquire, "openat") => 257,
        (Operation::Acquire, "fcntl") => 72,
        (Operation::Release, "close") => 3,
        _ => return Err(validation("invalid syscall for resource operation")),
    };
    let implementation = row["impl_hash"].as_str().unwrap_or_default();
    let registry = catalogs.get(implementation).ok_or_else(|| validation(format!(
        "resource boundary requires an approved package contract for Linux syscall {name}"
    )))?;
    if target == native::LINUX_X86_64
        && native::matches_syscall(package, row, name, number)?
        && matches!(registry.wrappers.get(implementation), Some(Entry::Recorded {
            syscall, number: recorded_number, provided_contract_hash,
            primitive_implementation_hash, outcome, effects, ..
        }) if syscall == name && *recorded_number == number
            && row["provided_contract_hash"] == provided_contract_hash.as_str()
            && registry.matches_builtin(primitive_implementation_hash, primitive)
            && match operation {
                Operation::Acquire if name == "fcntl" => {
                    matches!(outcome, Outcome::ProfiledCommands { selector, groups, .. }
                        if selector == "cmd" && groups.iter().any(|group| {
                            group.commands.get("F_DUPFD_CLOEXEC")
                                == Some(&super::native_resource::F_DUPFD_CLOEXEC)
                        }))
                        && effects.iter().any(|effect| matches!(effect, Effect::ControlDescriptor))
                }
                Operation::Acquire => matches!(outcome,
                    Outcome::ValueRange { min_success: 0, max_success: 2147483647,
                        meaning: ValueMeaning::FileDescriptor, can_fail: true })
                    && effects.iter().any(|effect| matches!(effect, Effect::AllocateDescriptor)),
                Operation::Release => close_effect(outcome, effects),
                Operation::Get => false,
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
    resolve_with_registry(package, reachable, wrappers, primitives, |implementation| catalogs.get(implementation))
}

fn resolve_with_registry<'a, 'r>(
    package: &'a Package,
    reachable: &BTreeSet<&'a str>,
    wrappers: &BTreeSet<&str>,
    primitives: &primitive_contracts::Boundaries<'_>,
    registry_for: impl Fn(&str) -> Option<&'r Registry>,
) -> Result<Boundaries<'a>> {
    resolve_bodies(package, reachable, wrappers, primitives, registry_for,
        |function, syscall, number, dedicated| match dedicated {
            Some(body) => function["canonical_body"] == body,
            None => native::matches_syscall(package, function, syscall, number).unwrap_or(false),
        })
}

// Keep the ABI, outcome, continuation and primitive checks common to the
// source reader and the offline canonical comparison. Only the comparison
// supplies a different way of recognizing the exact wrapper body.
fn resolve_bodies<'a, 'r>(
    package: &'a Package,
    reachable: &BTreeSet<&'a str>,
    wrappers: &BTreeSet<&str>,
    primitives: &primitive_contracts::Boundaries<'_>,
    registry_for: impl Fn(&str) -> Option<&'r Registry>,
    matches_body: impl Fn(&Value, &str, u16, Option<&str>) -> bool,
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
        let Some(registry) = registry_for(implementation) else {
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
                            && primitive["implementation_hash"].as_str()
                                .is_some_and(|resolved| registry.matches_builtin(implementation, resolved))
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
                        let (name, call_number, result, body) = mode.profile();
                        auxiliary = mode.trap().and_then(|trap| pin(trap, "builtin__trap"));
                        name == syscall
                            && call_number == *number
                            && matches_body(function, syscall, *number, Some(body))
                            && package
                                .function_signature(function)
                                .map_err(validation)?
                                .typed["result"]
                                == result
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
                            && matches_body(function, syscall, *number, None)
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

fn command_selector(syscall: &str, number: u16) -> Option<&'static str> {
    Some(match (syscall, number) {
        ("ioctl", 16) | ("fcntl", 72) | ("bpf", 321) | ("membarrier", 324) => "cmd",
        ("ptrace", 101) => "request",
        ("prctl", 157) | ("arch_prctl", 158) | ("keyctl", 250) => "option",
        ("futex", 202) | ("seccomp", 317) => "op",
        ("io_uring_register", 427) => "opcode",
        _ => return None,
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
                let successful_read = (syscall == "read" && number == 0
                    && matches!(buffer_access, Access::Writable)).then(|| ReadFrame {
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

    fn matches_operation(&self, syscall: &str, number: u16) -> bool {
        match (syscall, number) {
            ("execve", 59) | ("execveat", 322) => matches!(self, Self::ReplaceProcessImage),
            ("fork", 57) => matches!(self, Self::ForkContinuations),
            ("pause", 34) | ("rt_sigsuspend", 130) => matches!(self, Self::ErrorOnly { .. }),
            ("clone", 56) | ("clone3", 435) => matches!(
                self,
                Self::ContextualControl {
                    mode: ControlMode::CloneWithStackAndTlsConstraints
                }
            ),
            ("restart_syscall", 219) => matches!(
                self,
                Self::ContextualControl {
                    mode: ControlMode::KernelRestartBlock
                }
            ),
            ("reboot", 169) => matches!(
                self,
                Self::ContextualControl {
                    mode: ControlMode::SystemOrNamespaceReboot
                }
            ),
            ("exit", 60) | ("exit_group", 231) => matches!(self, Self::NoNormalReturn),
            _ => match command_selector(syscall, number) {
                Some(parameter) => matches!(self, Self::ProfiledCommands { selector, .. }
                    if selector == parameter),
                None => matches!(self, Self::ByteCount { .. } | Self::ValueRange { .. }),
            },
        }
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
    if checks.iter().any(|check| check["status"] == "REJECTED") {
        reply["ok"] = json!(false);
        reply["message"] = if checks.iter().any(|check| {
            check["status"] == "REJECTED" && check["predicate"] == READ_PREFIX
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
                if binding.interface.name != "builtin.syscall" {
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
    fn accepts_only_the_exact_ordinary_lseek_provider_and_edge() -> Result<()> {
        use llmlang_spg::semantic_identity::SemanticFunction;

        let packet: Value = serde_json::from_str(include_str!("../../reports/implementation-073-075-linux-lseek-review.json"))?;
        let wrapper = &packet["wrapper"];
        let make = |key: &str| SemanticFunction::new(
            wrapper["signature_hash"].as_str().unwrap(), wrapper[key]["canonical_ast"].clone(),
            wrapper["provided_contract_hash"].as_str().unwrap(), "x86_64", "linux",
        ).map_err(validation);
        let ordinary = make("ordinary")?;
        let comparison = make("comparison")?;
        let builtin = &packet["builtin"];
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
        assert_eq!(digest, UNIFIED_LSEEK_CATALOG);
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

    fn package() -> Package {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        let read = |name| {
            llmlang_spg::load(
                &root.join(name),
                super::super::VERSIONS,
                llmlang_spg::LoadOptions::default(),
            )
            .unwrap()
        };
        let mut syscalls = read("syscalls");
        let mut builtin = read("builtin");
        syscalls
            .tables
            .get_mut("functions")
            .unwrap()
            .append(builtin.tables.get_mut("functions").unwrap());
        syscalls
            .tables
            .get_mut("function_signatures")
            .unwrap()
            .append(builtin.tables.get_mut("function_signatures").unwrap());
        syscalls
    }

    #[test]
    fn rejects_modified_package_syscall_contracts() {
        let mut package = package();
        let rule = package.tables.get_mut("contract_rules").unwrap()
            .values_mut().next().unwrap();
        rule["predicate"]["syscall_boundary"]["entry"]["number"] = json!(u16::MAX);
        let error = Registry::from_rules(&package.tables["contract_rules"]).err().unwrap();
        assert!(error.message.contains("untrusted package syscall contracts"));
    }

    #[test]
    fn exact_read_and_write_boundaries_distinguish_result_range_from_buffer_frame() {
        let package = package();
        let registry = Registry::from_rules(&package.tables["contract_rules"]).unwrap().unwrap();
        for name in ["read", "write"] {
            let (id, _) = registry.wrappers.iter().find(|(_, entry)| {
                matches!(entry, Entry::Recorded { syscall, .. } if syscall == name)
            }).unwrap();
            let wrappers = BTreeSet::from([id.as_str()]);
            let mut reachable = wrappers.clone();
            for call in package.tables["verification_obligations"].values() {
                if call["caller_impl_hash"] == id.as_str() && call["kind"] == "call_compatibility" {
                    reachable.insert(call["callee_impl_hash"].as_str().unwrap());
                }
            }
            let primitives = primitive_contracts::resolve(
                &package, &reachable, &BTreeMap::new(), native::LINUX_X86_64,
            ).unwrap();
            let exact = resolve_with_registry(&package, &reachable, &wrappers, &primitives,
                |_| Some(&registry)).unwrap();
            assert_eq!(exact.rows[0]["status"], "ASSUMED");
            let model = &exact.models[id.as_str()];
            assert_eq!(exact.rows[0]["syscall_contract_hash"], model.assumption_hash);
            let cap = 0x7fff_f000;
            let premise = exact.byte_transfer_premise(&package, id, None).unwrap().unwrap();
            assert_eq!(premise.syscall_contract_hash, model.assumption_hash);
            assert_eq!(exact.rows[0]["primitive_contract_hash"], premise.primitive_contract_hash);
            assert_eq!((premise.buffer_parameter, premise.count_parameter), (1, 2));
            assert_eq!(premise.result.success_cap, cap as u32);
            assert_eq!(premise.requires_writable_buffer, name == "read");
            assert_eq!(premise.successful_read_prefix, name == "read");
            use llmlang_spg::canonical_ast::{
                dependent_call::{CallSite, ExtentAccess, ExtentObligation, SiteScope},
                PackageCall,
            };
            use super::super::dependent_buffer_source::{forward_premise, ForwardedFrame, TransferQuery};
            let slots = [1, 0, 3];
            let loan = ExtentObligation {
                callee_parameter: 1, callee_extent_parameter: 2,
                buffer_parameter: 0, extent_parameter: 3,
                requires: if name == "read" {
                    ExtentAccess::ExclusiveWritableRange
                } else {
                    ExtentAccess::InitializedReadableRange
                },
            };
            let attributed = forward_premise(&premise, &slots, std::slice::from_ref(&loan)).unwrap();
            let (body_hash, signature_hash, contract_hash) = ("aa".repeat(32), "bb".repeat(32), "cc".repeat(32));
            let scope = SiteScope {
                caller_package: "transfer_fixture", body_hash: &body_hash,
                function_signature_hash: &signature_hash, provided_contract_hash: &contract_hash,
                arch: "x86_64", os: "linux", call_site: 0,
            };
            let qualified_interface = format!("syscalls.{name}");
            let interface_hash = llmlang_spg::semantic_identity::interface_hash(
                &qualified_interface, &premise.subject.provided_contract_hash, &premise.subject.function_signature_hash,
            ).unwrap();
            let site = CallSite {
                path_conditions: Vec::new(),
                requirement: PackageCall {
                    required_interface_hash: interface_hash.clone(),
                    qualified_interface, package_slot: "syscalls".into(),
                    required_contract_hash: premise.subject.provided_contract_hash.clone(),
                    function_signature_hash: premise.subject.function_signature_hash.clone(),
                },
                argument_parameters: slots.into(),
                extent_obligations: vec![loan.clone()],
            };
            let provider = json!({
                "version_hash": "dd".repeat(32), "implementation_hash": id,
                "interface_hash": interface_hash,
                "provided_contract_hash": premise.subject.provided_contract_hash,
            });
            let query = TransferQuery { scope, site: &site, provider: &provider, premise: &premise };
            let evidence = query.identity(&attributed).unwrap();
            query.check(&attributed, &evidence).unwrap();
            let mut repinned = provider.clone();
            repinned["provider_imports"]["builtin:native_package"] = json!("ff".repeat(32));
            let repinned = TransferQuery { provider: &repinned, ..query };
            assert!(repinned.check(&attributed, &evidence).is_err());
            assert!(repinned.check(&attributed, &repinned.identity(&attributed).unwrap()).is_err());
            assert!(TransferQuery { scope: SiteScope { call_site: 1, ..scope }, ..query }
                .check(&attributed, &evidence).is_err());
            let foreign = TransferQuery { scope: SiteScope { arch: "aarch64", os: "macos", ..scope }, ..query };
            assert!(foreign.check(&attributed, &foreign.identity(&attributed).unwrap()).is_err());
            let mut wrong = forward_premise(&premise, &slots, std::slice::from_ref(&loan)).unwrap();
            wrong.caller_result.domain.success_cap -= 1;
            assert!(query.check(&wrong, &query.identity(&wrong).unwrap()).is_err());
            wrong.caller_result.domain = premise.result;
            wrong.caller_result.domain.errno_range.1 = -2;
            assert!(query.check(&wrong, &query.identity(&wrong).unwrap()).is_err());
            wrong.caller_result.domain = premise.result;
            wrong.successful_read_frame = Some(ForwardedFrame::PreserveReadSuffix {
                buffer_parameter: 2, count_parameter: 3,
            });
            assert!(query.check(&wrong, &query.identity(&wrong).unwrap()).is_err());
            let reported = serde_json::to_value(&attributed).unwrap();
            assert_eq!(reported["status"], "ASSUMED");
            assert_eq!(reported["provider_premise"]["syscall_contract_hash"], model.assumption_hash);
            assert_eq!(reported["provider_premise"]["primitive_contract_hash"], premise.primitive_contract_hash);
            assert_eq!(reported["caller_buffer_parameter"], 0);
            assert_eq!(reported["caller_count_parameter"], 3);
            assert_eq!(reported["caller_result"], json!({
                "count_parameter": 3, "success_cap": cap, "errno_range": [-4095, -1],
            }));
            assert_eq!(attributed.caller_result.count_parameter, 3);
            assert_eq!(attributed.caller_result.domain.ranges(Some(u64::MAX)), [(-4095, -1), (0, cap)]);
            if name == "read" {
                assert!(matches!(attributed.successful_read_frame, Some(ForwardedFrame::PreserveReadSuffix {
                    buffer_parameter: 0, count_parameter: 3,
                })));
                assert_eq!(reported["successful_read_frame"], json!({
                    "kind": "preserve_read_suffix", "buffer_parameter": 0, "count_parameter": 3,
                }));
            } else {
                assert!(attributed.successful_read_frame.is_none());
                assert_eq!(reported["successful_read_frame"], Value::Null);
            }
            assert!(forward_premise(&premise, &[1, 0, 2], std::slice::from_ref(&loan)).is_err());
            let wrong_access = ExtentObligation {
                requires: match loan.requires {
                    ExtentAccess::ExclusiveWritableRange => ExtentAccess::InitializedReadableRange,
                    ExtentAccess::InitializedReadableRange => ExtentAccess::ExclusiveWritableRange,
                },
                ..loan.clone()
            };
            assert!(forward_premise(&premise, &slots, &[wrong_access]).is_err());
            let duplicate = ExtentObligation { callee_extent_parameter: 0, ..loan.clone() };
            assert!(forward_premise(&premise, &slots, &[loan, duplicate]).is_err());
            assert_eq!(model.domain.ranges(None), [(-4095, -1), (0, cap)]);
            assert_eq!(model.domain.ranges(Some(u64::MAX)), [(-4095, -1), (0, cap)]);
            // Independent small oracle: a read may change each byte before
            // the returned count. Every other in-bounds byte stays unchanged.
            // Negative outcomes supply no successful-read frame.
            for requested in 0..=8 {
                assert_eq!(model.domain.ranges(Some(requested)), [(-4095, -1), (0, requested as i64)]);
                let caller = [32, 0, 0, requested];
                let bound = caller[attributed.caller_result.count_parameter];
                let actual = attributed.caller_result.domain.ranges(Some(bound));
                for result in [-4096, -4095, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9] {
                    let allowed = (-4095..=-1).contains(&result) || (0..=requested as i64).contains(&result);
                    assert_eq!(actual.iter().any(|(low, high)| (*low..=*high).contains(&result)), allowed);
                    let possible_read = name == "read" && result >= 0 && result as u64 <= requested;
                    let relocated_prefix = attributed.successful_read_frame.as_ref().and_then(|frame| match frame {
                        ForwardedFrame::PreserveReadSuffix { buffer_parameter, count_parameter } => {
                            assert_eq!(caller[*buffer_parameter], 32);
                            attributed.caller_result.domain.read_prefix(caller[*count_parameter], result)
                        }
                    });
                    assert_eq!(relocated_prefix, possible_read.then(|| 0..result as u64));
                    let may_change: Vec<_> = (0..requested)
                        .map(|index| possible_read && (index as i64) < result)
                        .collect();
                    for (index, may_change) in may_change.into_iter().enumerate() {
                        assert_eq!(exact.read_preserves_byte(id, requested, result, index as u64),
                            possible_read && !may_change, "{name}: {requested}, {result}, {index}");
                    }
                    assert!(!exact.read_preserves_byte(id, requested, result, requested));
                }
            }
            assert!(!exact.read_preserves_byte("unknown", 8, 6, 6));
            let unselected = resolve_with_registry(&package, &reachable, &wrappers, &primitives,
                |_| None).unwrap();
            assert!(!unselected.read_preserves_byte(id, 8, 6, 6));
            assert!(unselected.byte_transfer_premise(&package, id, None).unwrap().is_none());
        }
    }

    #[test]
    fn syscall_forms_match_the_exact_catalog_and_reject_incompatible_use() {
        let package = package();
        let registry = Registry::from_rules(&package.tables["contract_rules"]).unwrap().unwrap();
        for (name, compatible, incompatible) in [
            (
                "execve",
                Some("abi_result_range(-4095, -1)"),
                Some("abi_result_range(0, 0)"),
            ),
            (
                "execveat",
                Some("abi_result_range(-4095, -1)"),
                Some("abi_result_range(0, 0)"),
            ),
            (
                "fork",
                Some("abi_result_range(-4095, 2147483647)"),
                Some("abi_result_range(-4095, 0)"),
            ),
            (
                "pause",
                Some("abi_result_range(-4, -4)"),
                Some("abi_result_range(0, 0)"),
            ),
            (
                "rt_sigsuspend",
                Some("abi_result_range(-22, -4)"),
                Some("abi_result_range(-14, -4)"),
            ),
            ("rt_sigreturn", None, None),
            ("vfork", None, None),
            ("uretprobe", None, None),
            ("clone", None, None),
            ("clone3", None, None),
            ("reboot", None, None),
            ("restart_syscall", None, None),
            ("fcntl", None, None),
            ("ioctl", None, None),
            ("arch_prctl", None, None),
            ("bpf", None, None),
            ("futex", None, None),
            ("io_uring_register", None, None),
            ("keyctl", None, None),
            ("membarrier", None, None),
            ("prctl", None, None),
            ("ptrace", None, None),
            ("seccomp", None, None),
        ] {
            let (id, entry) = registry.wrappers.iter().find(|(_, entry)| {
                matches!(entry, Entry::Recorded { syscall, .. } if syscall == name)
            }).unwrap();
            let mut reachable = BTreeSet::from([id.as_str()]);
            for call in package.tables["verification_obligations"].values() {
                if call["caller_impl_hash"] == id.as_str() && call["kind"] == "call_compatibility" {
                    reachable.insert(call["callee_impl_hash"].as_str().unwrap());
                }
            }
            let primitives = primitive_contracts::resolve(
                &package,
                &reachable,
                &BTreeMap::new(),
                native::LINUX_X86_64,
            )
            .unwrap();
            let wrappers = BTreeSet::from([id.as_str()]);
            let check = |entry| {
                let selected = Registry {
                    schema: SCHEMA.into(),
                    kernel_commit: registry.kernel_commit.clone(),
                    assumptions: serde_json::from_value(json!(registry.assumptions)).unwrap(),
                    abi_call_sources: registry.abi_call_sources.clone(),
                    abi_error_sources: registry.abi_error_sources.clone(),
                    legacy_builtin_implementations: registry.legacy_builtin_implementations.clone(),
                    wrappers: BTreeMap::from([(id.clone(), entry)]),
                };
                resolve_with_registry(&package, &reachable, &wrappers, &primitives, |_| Some(&selected))
                    .unwrap()
            };

            let good = check(serde_json::from_value(json!(entry)).unwrap());
            assert_eq!(good.rows[0]["status"], "ASSUMED", "{name}");
            let rules =
                |predicate| json!({"kind": "ensures", "predicate": predicate, "rule_hash": "test"});
            let assert_status = |predicate, status| {
                let result = good.check(id, &[&rules(predicate)], &json!({})).unwrap();
                assert_eq!(
                    result.as_ref().and_then(|row| row["status"].as_str()),
                    status,
                    "{name}"
                );
            };
            if let (Some(compatible), Some(incompatible)) = (compatible, incompatible) {
                assert_status(compatible, Some("PROVED_UNDER_ASSUMPTION"));
                assert_status(incompatible, Some("REJECTED"));
            } else {
                assert_status(
                    "abi_result_range(-9223372036854775808, 9223372036854775807)",
                    None,
                );
            }

            let mut wrong = json!(entry);
            let outcome = &mut wrong["outcome"];
            match name {
                "execve" | "execveat" => *outcome = json!({"kind": "fork_continuations"}),
                "fork" | "pause" | "rt_sigsuspend" => {
                    *outcome = json!({"kind": "replace_process_image"})
                }
                "rt_sigreturn" | "vfork" => {
                    outcome["mode"] = json!({"kind": "return_probe_trampoline"});
                }
                "uretprobe" => outcome["mode"] = json!({"kind": "shared_stack_child"}),
                "clone" | "clone3" | "reboot" => outcome["mode"] = json!("kernel_restart_block"),
                "restart_syscall" => outcome["mode"] = json!("system_or_namespace_reboot"),
                "fcntl" | "ioctl" | "arch_prctl" | "bpf" | "futex" | "io_uring_register"
                | "keyctl" | "membarrier" | "prctl" | "ptrace" | "seccomp" => {
                    outcome["selector"] = json!("fd");
                }
                _ => unreachable!(),
            }
            let bad = check(serde_json::from_value(wrong).unwrap());
            assert_eq!(bad.missing[0]["status"], "UNSUPPORTED", "{name}");
            assert!(bad.models.is_empty(), "{name}");
            let mut collapsed = json!(entry);
            collapsed["outcome"] = json!({
                "kind": "value_range", "min_success": 0, "max_success": 0,
                "meaning": "status", "can_fail": true,
            });
            let collapsed = check(serde_json::from_value(collapsed).unwrap());
            assert_eq!(collapsed.missing[0]["status"], "UNSUPPORTED", "{name}");
            assert!(collapsed.models.is_empty(), "{name}");

            let revoked = check(Entry::Revoked {
                reason: "test revocation".into(),
            });
            assert_eq!(revoked.missing[0]["status"], "UNSUPPORTED", "{name}");
            assert_eq!(revoked.missing[0]["reason"], "test revocation", "{name}");
            assert!(revoked.models.is_empty(), "{name}");
        }
    }
}
