//! Scoped result domains for exact Linux syscall wrappers.

use super::{hash, native, primitive_contracts, validation, BTreeMap, BTreeSet, Package, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::OnceLock;

const SCHEMA: &str = "llmlang-linux-syscall-contracts/v2";
const RANGE: &str = "abi_result_range(";
const ERRNO_WORDS: (i64, i64) = (-4095, -1);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registry {
    schema: String,
    kernel_commit: String,
    assumptions: Vec<Environment>,
    abi_error_sources: Vec<String>,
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
    },
    Revoked {
        reason: String,
    },
}

#[derive(Deserialize, Serialize)]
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
        min_success: u64,
        max_success: u64,
        meaning: ValueMeaning,
        can_fail: bool,
    },
    NoNormalReturn,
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
}

fn registry() -> Result<&'static Registry> {
    static REGISTRY: OnceLock<std::result::Result<Registry, String>> = OnceLock::new();
    REGISTRY
        .get_or_init(|| {
            let registry: Registry = serde_json::from_str(include_str!("syscall_contracts.json"))
                .map_err(|error| format!("invalid syscall contract registry: {error}"))?;
            if registry.schema != SCHEMA {
                return Err("unknown syscall contract registry schema".into());
            }
            if registry.abi_error_sources.is_empty()
                || registry.wrappers.values().any(|entry| match entry {
                    Entry::Recorded { outcome, sources, .. } => sources.is_empty() || !outcome.valid(),
                    Entry::Revoked { reason } => reason.trim().is_empty(),
                })
            {
                return Err("invalid syscall outcome or missing provenance".into());
            }
            Ok(registry)
        })
        .as_ref()
        .map_err(|error| super::ServerError::new("ToolError", error.clone()))
}

pub(super) fn is_range(predicate: &Value) -> bool {
    predicate.as_str().is_some_and(|text| text.starts_with(RANGE))
}

pub(super) fn parse_range(predicate: &Value) -> Result<(i64, i64)> {
    let invalid = || validation("expected abi_result_range(min, max) with ordered signed decimal I64 endpoints");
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
) -> Result<Boundaries<'a>> {
    let registry = registry()?;
    let target = json!({"arch": "x86_64", "os": "linux"});
    let mut result = Boundaries::default();
    let mut incoming = BTreeMap::<&str, Vec<&Value>>::new();
    let mut outgoing = BTreeMap::<&str, Vec<&Value>>::new();
    for call in package.tables["verification_obligations"].values() {
        if call["kind"] != "call_compatibility" {
            continue;
        }
        if let (Some(caller), Some(callee)) = (
            call["caller_impl_hash"].as_str().filter(|id| reachable.contains(id)),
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
            "status": "UNMODELED",
        });
        match registry.wrappers.get(implementation) {
            Some(entry @ Entry::Recorded {
                syscall, number, provided_contract_hash, primitive_implementation_hash,
                outcome, ..
            }) => {
                let calls = outgoing.get(implementation).map(Vec::as_slice).unwrap_or_default();
                let primitive = primitives.rows.iter().find(|primitive| {
                    primitive["status"] == "ASSUMED"
                        && primitive["primitive"] == "builtin__syscall"
                        && primitive["implementation_hash"] == *primitive_implementation_hash
                });
                let matching_call = matches!(calls, [call]
                    if call["callee_impl_hash"] == *primitive_implementation_hash
                        && primitive.is_some_and(|primitive|
                            call["caller_required_contract_hash"] == primitive["contract_hash"]));
                if matching_call
                    && function["provided_contract_hash"] == *provided_contract_hash
                    && native::matches_syscall(package, function, syscall, *number)?
                    && outcome.matches_signature(package, function)?
                {
                    let primitive = primitive.expect("matching syscall primitive");
                    let fact = json!({
                        "kernel_commit": registry.kernel_commit,
                        "assumptions": registry.assumptions,
                        "abi_error": {
                            "min": ERRNO_WORDS.0, "max": ERRNO_WORDS.1,
                            "sources": registry.abi_error_sources,
                        },
                        "entry": entry,
                    });
                    let identity = format!("sha256:{}", hash(&(
                        SCHEMA, &target, implementation, &primitive["primitive_contract_hash"], &fact,
                    ))?);
                    row["syscall_contract"] = fact;
                    row["syscall_contract_hash"] = json!(identity);
                    row["primitive_contract_hash"] = primitive["primitive_contract_hash"].clone();
                    row["status"] = json!("ASSUMED");
                    let ranges = outcome.ranges();
                    if !ranges.is_empty() {
                        result.models.insert(implementation, (ranges, identity));
                    }
                } else {
                    row["reason"] = json!("recorded syscall contract does not match the resolved ABI boundary");
                }
            }
            Some(Entry::Revoked { reason }) => row["reason"] = json!(reason),
            None => {}
        }
        if row["reason"].is_string() {
            row["status"] = json!("UNSUPPORTED");
            result.missing.push(row.clone());
        }
        result.rows.push(row);
    }
    Ok(result)
}

impl Outcome {
    fn valid(&self) -> bool {
        match self {
            Self::ValueRange { min_success, max_success, .. } => {
                min_success <= max_success && i64::try_from(*max_success).is_ok()
            }
            _ => true,
        }
    }

    fn ranges(&self) -> Vec<(i64, i64)> {
        match self {
            Self::ByteCount { max_success, .. } => vec![ERRNO_WORDS, (0, i64::from(*max_success))],
            Self::ValueRange { min_success, max_success, can_fail, .. } => {
                let mut ranges = vec![(*min_success as i64, *max_success as i64)];
                if *can_fail {
                    ranges.insert(0, ERRNO_WORDS);
                }
                ranges
            }
            Self::NoNormalReturn => Vec::new(),
        }
    }

    fn matches_signature(&self, package: &Package, function: &Value) -> Result<bool> {
        let Self::ByteCount {
            count_parameter: count,
            buffer_parameter: buffer,
            buffer_access: access,
            ..
        } = self else {
            // The resolved raw ABI call already validates the result type.
            return Ok(true);
        };
        let signature = package.function_signature(function).map_err(validation)?.typed;
        let parameters = signature["parameters"]
            .as_array()
            .ok_or_else(|| validation("missing syscall parameters"))?;
        let buffer_type = match access {
            Access::ReadableInitialized => format!("ReadBuffer<{count}>"),
            Access::Writable => format!("WriteBuffer<{count}>"),
        };
        Ok(parameters.iter().any(|param| {
            param["name"] == count.as_str() && param["type"] == "Usize"
        }) && parameters.iter().any(|param| {
            param["name"] == buffer.as_str() && param["type"] == buffer_type
        }))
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
        if rules.is_empty() || !rules.iter().all(|rule| {
            rule["kind"] == "ensures" && is_range(&rule["predicate"])
        }) {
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
