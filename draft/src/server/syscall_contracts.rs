//! Scoped result domains for exact Linux syscall wrappers.

use super::{hash, native, primitive_contracts, validation, BTreeMap, BTreeSet, Package, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}, sync::Arc};
use sha2::{Digest, Sha256};

const SCHEMA: &str = "llmlang-linux-syscall-contracts/v3";
pub(super) const FILE_NAME: &str = "syscall_contracts.pb";
const MAX_ARTIFACT_BYTES: u64 = 16 * 1024 * 1024;
const TRUSTED_DIGESTS: &[&str] = &[
    "381e361eb7bfe98e523191700a4157689157641a99c35f70737037937b76ab4d",
];
const RANGE: &str = "abi_result_range(";
const ERRNO_WORDS: (i64, i64) = (-4095, -1);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Registry {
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

impl Registry {
    fn decode(bytes: &[u8]) -> Result<Self> {
        let registry: Self = serde_json::from_value(
            llmlang_spg::syscall_artifact::decode(bytes).map_err(validation)?,
        ).map_err(validation)?;
        if registry.schema != SCHEMA {
            return Err(validation("unknown syscall contract registry schema"));
        }
        if registry.kernel_commit.len() != 40
            || !registry.kernel_commit.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            || registry.assumptions != [Environment::NativeLinuxX86_64, Environment::NoReturnInterposition]
            || registry.abi_call_sources.is_empty()
            || registry.abi_error_sources.is_empty()
            || registry.wrappers.is_empty()
            || registry.wrappers.values().any(|entry| match entry {
                Entry::Recorded { outcome, sources, declaration, .. } => {
                    sources.is_empty() || !outcome.valid() || !declaration.valid(outcome)
                }
                Entry::Revoked { reason } => reason.trim().is_empty(),
            })
        {
            return Err(validation("invalid syscall outcome or missing provenance"));
        }
        Ok(registry)
    }
}

fn read_artifact(path: &Path, digest: &str) -> Result<Vec<u8>> {
    if !TRUSTED_DIGESTS.contains(&digest) {
        return Err(validation("untrusted syscall contract artifact digest"));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(MAX_ARTIFACT_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_ARTIFACT_BYTES || format!("{:x}", Sha256::digest(&bytes)) != digest {
        return Err(validation("syscall contract artifact digest mismatch"));
    }
    Ok(bytes)
}

fn stored_path(root: &Path, digest: &str) -> PathBuf {
    root.join("syscall-contracts").join(format!("{digest}.pb"))
}

pub(super) fn import_artifact(root: &Path, package: &Path, digest: &str) -> Result<Registry> {
    let bytes = read_artifact(&package.join(FILE_NAME), digest)?;
    let registry = Registry::decode(&bytes)?;
    let path = stored_path(root, digest);
    let directory = path.parent().expect("artifact store directory");
    fs::create_dir_all(directory)?;
    let mut temp = tempfile::NamedTempFile::new_in(directory)?;
    temp.write_all(&bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|error| error.error)?;
    Ok(registry)
}

pub(super) fn load_artifact(root: &Path, digest: &str) -> Result<Registry> {
    // Validate the reference before using it in a filesystem path.
    if !TRUSTED_DIGESTS.contains(&digest) {
        return Err(validation("untrusted syscall contract artifact digest"));
    }
    Registry::decode(&read_artifact(&stored_path(root, digest), digest)?)
}

pub(super) fn export_artifact(root: &Path, package: &Path, digest: &str) -> Result<()> {
    if !TRUSTED_DIGESTS.contains(&digest) {
        return Err(validation("untrusted syscall contract artifact digest"));
    }
    let bytes = read_artifact(&stored_path(root, digest), digest)?;
    fs::write(package.join(FILE_NAME), bytes)?;
    Ok(())
}

#[derive(Default)]
pub(super) struct Catalogs(BTreeMap<String, Arc<Registry>>);

impl Catalogs {
    pub(super) fn insert(&mut self, registry: &Arc<Registry>, functions: &llmlang_spg::Rows) -> Result<()> {
        for implementation in registry.wrappers.keys().filter(|hash| functions.contains_key(*hash)) {
            let selected = self.0.entry(implementation.clone()).or_insert_with(|| registry.clone());
            if !Arc::ptr_eq(selected, registry) {
                return Err(validation("conflicting syscall contracts for a selected implementation"));
            }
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
    operation: super::native_resource::Operation,
) -> Result<()> {
    use super::native_resource::Operation;
    let (name, number) = match operation {
        Operation::Acquire => ("openat", 257),
        Operation::Release => ("close", 3),
        Operation::Get => return Ok(()),
    };
    let implementation = row["impl_hash"].as_str().unwrap_or_default();
    let registry = catalogs.get(implementation).ok_or_else(|| validation(format!(
        "resource boundary requires a package contract for Linux syscall {name}"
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
                Operation::Acquire => matches!(outcome,
                    Outcome::ValueRange { min_success: 0, max_success: 2147483647,
                        meaning: ValueMeaning::FileDescriptor, can_fail: true })
                    && effects.iter().any(|effect| matches!(effect, Effect::AllocateDescriptor)),
                Operation::Release => matches!(outcome,
                    Outcome::ValueRange { min_success: 0, max_success: 0,
                        meaning: ValueMeaning::Status, can_fail: true })
                    && effects.iter().any(|effect| matches!(effect, Effect::MayCloseDescriptor)),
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
    models: BTreeMap<&'a str, (Vec<(i64, i64)>, String)>,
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
            row["reason"] = json!("no trusted syscall contract artifact for this wrapper");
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
                            && function["canonical_body"] == body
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
                            && native::matches_syscall(package, function, syscall, *number)
                                .unwrap_or(false)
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
                    let ranges = outcome.ranges();
                    if !ranges.is_empty() {
                        result.models.insert(implementation, (ranges, identity));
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

    fn ranges(&self) -> Vec<(i64, i64)> {
        match self {
            Self::ByteCount { max_success, .. } => vec![ERRNO_WORDS, (0, i64::from(*max_success))],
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
        }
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
        Ok(parameters
            .iter()
            .any(|param| param["name"] == count.as_str() && param["type"] == "Usize")
            && parameters
                .iter()
                .any(|param| param["name"] == buffer.as_str() && param["type"] == buffer_type))
    }
}

impl Boundaries<'_> {
    pub(super) fn attach(self, reply: &mut Value, checks: Vec<Value>) {
        if checks.iter().any(|check| check["status"] == "REJECTED") {
            reply["ok"] = json!(false);
            reply["message"] = json!("a syscall outcome domain violates a required contract");
            reply["report"]["status"] = json!("REJECTED");
        }
        if !self.rows.is_empty() {
            reply["report"]["syscall_boundaries"] = json!(self.rows);
        }
        if !checks.is_empty() {
            reply["report"]["syscall_checks"] = json!(checks);
        }
    }

    // This establishes implication between closed intervals under the recorded
    // assumption, without proving the Linux implementation or a caller body.
    pub(super) fn check(
        &self,
        implementation: &str,
        rules: &[&Value],
        check: &Value,
    ) -> Result<Option<Value>> {
        let Some((ranges, identity)) = self.models.get(implementation) else {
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
        evidence["syscall_contract_hash"] = json!(identity);
        evidence["status"] = json!("PROVED_UNDER_ASSUMPTION");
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
    fn package_artifact_is_verified_and_retained_by_digest() {
        let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/syscalls");
        let store = tempfile::tempdir().unwrap();
        let exported = tempfile::tempdir().unwrap();
        let digest = TRUSTED_DIGESTS[0];

        let registry = import_artifact(store.path(), &package, digest).unwrap();
        assert_eq!(registry.wrappers.len(), 358);
        assert_eq!(load_artifact(store.path(), digest).unwrap().wrappers.len(), 358);
        export_artifact(store.path(), exported.path(), digest).unwrap();
        assert_eq!(
            fs::read(exported.path().join(FILE_NAME)).unwrap(),
            fs::read(package.join(FILE_NAME)).unwrap(),
        );

        fs::write(exported.path().join(FILE_NAME), b"tampered").unwrap();
        let error = import_artifact(store.path(), exported.path(), digest).err().unwrap();
        assert!(error.message.contains("artifact digest mismatch"));
        assert_eq!(load_artifact(store.path(), digest).unwrap().wrappers.len(), 358);
        let error = import_artifact(store.path(), &package, &"0".repeat(64)).err().unwrap();
        assert!(error.message.contains("untrusted syscall contract artifact digest"));
    }

    #[test]
    fn syscall_forms_match_the_exact_catalog_and_reject_incompatible_use() {
        let package = package();
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/syscalls");
        let bytes = read_artifact(&directory.join(FILE_NAME), TRUSTED_DIGESTS[0]).unwrap();
        let registry = Registry::decode(&bytes).unwrap();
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
