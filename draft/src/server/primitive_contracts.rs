//! Reviewable assumptions on exact compiler-primitive wrappers for the native target.

use super::{builtin::{self, atomic, errno, host_thread}, hash, native, scalar_source, BTreeMap, BTreeSet, Package, Result, ServerError};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::OnceLock;
#[path="../primitive_review.rs"]
mod review;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registry {
    schema: String,
    target: Target,
    contracts: BTreeMap<String, PrimitiveContract>,
    #[serde(default)]
    floating_providers: BTreeMap<String, FloatingProviderContract>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    arch: String,
    os: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PrimitiveContract {
    primitive: String,
    provided_contract_hash: String,
    requires: Vec<Premise>,
    outcomes: Vec<Outcome>,
    effects: Vec<Effect>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FloatingProviderContract {
    provided_contract_hash: String,
    primitives: BTreeSet<String>,
    callees: BTreeSet<String>,
    outcome: Outcome,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Premise {
    LinuxX86_64SyscallArguments { number: String, words: [String; 6] },
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Outcome {
    RawLinuxSyscallResult {
        continuation_calls: Vec<u64>,
        continuation_result: i64,
    },
    FormattedErrnoBytes {
        parameter: String,
        prefix: String,
        suffix: String,
    },
    NulTerminatedCopy {
        parameter: String,
        reject_interior_nul: bool,
    },
    AbortsProcess,
    Ipv4SocketAddress {
        family: u16,
        address: [u8; 4],
        port_parameter: String,
        port_order: PortOrder,
    },
    ExactSizeInBytes {
        r#type: String,
        value: u64,
    },
    FloatingSquareRoot {
        parameter: String,
    },
    SourceOperation {
        operation: String,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum PortOrder {
    Network,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Effect {
    SelectedSyscall,
    Allocate,
    TerminateProcess,
    ReadBlock,
    MutateReceiver,
}

#[derive(Default)]
pub(super) struct Boundaries<'a> {
    pub source_abort: BTreeMap<String, Value>,
    pub rows: Vec<Value>,
    pub missing: Vec<Value>,
    pub dependencies: BTreeMap<&'a str, BTreeSet<&'a str>>,
    pub floating_models: BTreeMap<&'a str, Value>,
}

fn registry() -> Result<&'static Registry> {
    static REGISTRY: OnceLock<std::result::Result<Registry, String>> = OnceLock::new();
    REGISTRY
        .get_or_init(|| {
            let Some(review) = review::selected()? else {
                return Ok(Registry {
                    schema: "llmlang-primitive-contracts/v1".into(),
                    target: Target { arch: String::new(), os: String::new() },
                    contracts: BTreeMap::new(), floating_providers: BTreeMap::new(),
                });
            };
            let registry: Registry = serde_json::from_str(&review.contracts)
                .map_err(|error| format!("invalid primitive registry: {error}"))?;
            if registry.schema != "llmlang-primitive-contracts/v1" {
                return Err("unknown primitive registry schema".into());
            }
            Ok(registry)
        })
        .as_ref()
        .map_err(|error| ServerError::new("ToolError", error.clone()))
}

impl Registry {
    /// Raw registrations are selected by the semantic reference, independent
    /// of the historical implementation keys in the target review. Require
    /// every review for this registration to agree before consuming any one.
    fn reviewed_model(&self, name: &str, contract: &str, entry: &Value) -> Option<&PrimitiveContract> {
        let mut matches = self.contracts.values().filter(|model| {
            model.primitive == name && model.provided_contract_hash == contract
        });
        let first = matches.next()?;
        std::iter::once(first).chain(matches)
            .all(|model| serde_json::to_value(model).is_ok_and(|value| value == *entry))
            .then_some(first)
    }

    /// Use the same outcome for the native call and its recorded assumption.
    fn source_model(&self, name: &str, contract: &str, entry: &Value) -> Option<builtin::SourceOperation> {
        let model = self.reviewed_model(name, contract, entry)?;
        let [Outcome::SourceOperation { operation }] = model.outcomes.as_slice() else {
            return None;
        };
        builtin::source_operation(operation)
    }
}

pub(super) fn operation(
    row: &Value,
    target: native::Target<'_>,
) -> Result<Option<builtin::SourceOperation>> {
    let registry = registry()?;
    if target != (&registry.target.arch, &registry.target.os) {
        return Ok(None);
    }
    if row["canonical_body"]["body"]["kind"] == llmlang_spg::primitive::SOURCE {
        let name = super::unified_source::primitive_name(row)?
            .ok_or_else(|| super::validation("missing source primitive registration"))?;
        let contract = row["provided_contract_hash"].as_str().unwrap_or_default();
        let entry = llmlang_spg::primitive::registration(name, contract).map_err(super::validation)?;
        return registry.source_model(name, contract, &entry).map(Some)
            .ok_or_else(|| super::validation("missing native model for source primitive"));
    }
    let entry = row["impl_hash"]
        .as_str()
        .and_then(|id| registry.contracts.get(id));
    let Some(model) = entry.filter(|model| row["provided_contract_hash"] == model.provided_contract_hash) else {
        return Ok(None);
    };
    let [Outcome::SourceOperation { operation }] = model.outcomes.as_slice() else {
        return Ok(None);
    };
    if model.primitive.strip_prefix(builtin::PREFIX) != Some(operation) {
        return Ok(None);
    }
    Ok(builtin::source_operation(operation))
}

/// Emit an already typed length observation through the same primitive
/// implementation as the provider. Callers check source resolution first.
pub(super) fn sequence_length(operand: syn::Expr) -> syn::Expr {
    let operation = llmlang_spg::primitive::SEQUENCE_LENGTH
        .strip_prefix(builtin::PREFIX)
        .and_then(builtin::source_operation)
        .expect("registered sequence primitive");
    operation.lower(&std::iter::once(operand).collect())
}

pub(super) fn runtime_digest() -> Result<&'static str> {
    static DIGEST: OnceLock<String> = OnceLock::new();
    if let Some(digest) = DIGEST.get() {
        return Ok(digest);
    }
    let runtime = hash(&[
        "llmlang-primitive-runtime/v3",
        include_str!("native.rs"),
        include_str!("native_runtime.rs"),
        include_str!("native_runtime_std.rs"),
        include_str!("native_small_float.rs"),
        include_str!("native_f80.rs"),
        include_str!("native_simd.rs"),
        include_str!("builtin.rs"),
        include_str!("native_atomic_runtime.rs"),
        include_str!("native_host_thread.rs"),
        include_str!("native_pthread.rs"),
        include_str!("native_local_tasks.rs"),
        include_str!("c_abi.rs"),
        include_str!("native_errno.rs"),
        include_str!("native_errno_provider.rs"),
        include_str!("native_errno_start.rs"),
        include_str!("native_start.rs"),
    ])?;
    let runtime = format!("sha256:{runtime}");
    Ok(DIGEST.get_or_init(|| runtime))
}

pub(super) fn resolve<'a>(
    package: &'a Package,
    reachable: &BTreeSet<&'a str>,
    edges: &BTreeMap<&'a str, Vec<&'a str>>,
    (arch, os): native::Target<'_>,
) -> Result<Boundaries<'a>> {
    let mut reverse = BTreeMap::<_, BTreeSet<_>>::new();
    for (&caller, callees) in edges {
        if reachable.contains(caller) {
            for &callee in callees {
                reverse.entry(callee).or_default().insert(caller);
            }
        }
    }
    let registry = registry()?;
    let runtime = runtime_digest()?;
    let mut result = Boundaries::default();
    for &implementation in reachable {
        let function = &package.tables["functions"][implementation];
        let (arch, os) = if llmlang_spg::target_scope(function).map_err(super::validation)? == native::MACOS_AARCH64 {
            native::MACOS_AARCH64
        } else {
            (arch, os)
        };
        let target = json!({"arch": arch, "os": os});
        let foreign = package.c_import(function).map_err(super::validation)?;
        if foreign.as_ref().is_some_and(|declaration| declaration.effect.is_some()) {
            return Err(ServerError::new("UnsupportedProfile",
                "native resource effects require a contract model"));
        }
        let wrapper = if package.is_unified_profile() {
            super::unified_source::primitive_name(function)?
        } else {
            None
        };
        let mut primitives = if foreign.is_some() {
            BTreeSet::from(["c_import".into()])
        } else if let Some(name) = wrapper {
            BTreeSet::from([name.to_owned()])
        } else if let Some(source) = function["canonical_body"].as_str().or_else(|| super::unified_float::source(function)).or_else(|| super::unified_simd::source(function)) {
            let mut names = builtin::primitive_references(source)?;
            if builtin::uses_register_asm(source) {
                names.insert("register_asm".into());
            }
            if builtin::uses_cpu_supports(source) {
                names.insert("cpu_supports".into());
            }
            if package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
                && native::uses_unsafe_source(source)
            {
                names.insert("unsafe_source".into());
            }
            names
        } else {
            continue;
        };
        if primitives.contains("builtin__fail")
            && scalar_source::supported_signature(package, function)
        {
            // Scalar failure already has executable and proof semantics.
            primitives.remove("builtin__fail");
        }
        if primitives.is_empty() {
            continue;
        }

        let mut affected = BTreeSet::new();
        let mut pending = vec![implementation];
        while let Some(caller) = pending.pop() {
            if affected.insert(caller) {
                pending.extend(reverse.get(caller).into_iter().flatten().copied());
                result
                    .dependencies
                    .entry(caller)
                    .or_default()
                    .insert(implementation);
            }
        }
        let calls: Vec<_> = package.tables["verification_obligations"]
            .values()
            .filter(|row| {
                row["kind"] == "call_compatibility"
                    && row["callee_impl_hash"] == implementation
                    && row["caller_impl_hash"]
                        .as_str()
                        .is_some_and(|caller| reachable.contains(caller))
            })
            .collect();
        let provided = &function["provided_contract_hash"];
        // The individual assembly and feature-query boundaries remain opaque.
        // A floating model is admitted for a complete audited provider with
        // the exact selected fallback implementations on this target.
        if let Some(provider) = registry.floating_providers.get(implementation).filter(|provider| {
            (registry.target.arch.as_str(), registry.target.os.as_str()) == (arch, os)
                && provided.as_str() == Some(provider.provided_contract_hash.as_str())
                && primitives == provider.primitives
                && edges.get(implementation).into_iter().flatten().copied().collect::<BTreeSet<_>>()
                    == provider.callees.iter().map(String::as_str).collect()
        }) {
            let identity = hash(&(
                "llmlang-guarded-floating-provider/v1", &target, implementation, &runtime,
                &package.manifest.language_version, &package.manifest.language_component_registry_digest,
                provider,
            ))?;
            let identity = format!("sha256:{identity}");
            // The verification assumption retains the runtime digest.
            // Projection takes only the separate registration identity.
            let reference = llmlang_spg::primitive::guarded_reference(implementation)
                .map_err(super::validation)?;
            result.floating_models.insert(implementation, json!({
                "outcome": provider.outcome, "contract_hash": identity,
                "primitive_reference": reference,
                "platform_premise": super::proof_platform::Fact::LinuxX86_64GuardedFloating,
            }));
            result.rows.push(json!({
                "kind": "primitive_conformance", "implementation_hash": implementation,
                "contract_hash": provided, "primitive": "guarded_floating_provider",
                "target": target, "primitive_runtime_digest": runtime, "calls": calls,
                "primitive_contract_hash": identity, "primitive_contract": provider,
                "status": "ASSUMED",
            }));
        }
        let first_boundary = result.rows.len();
        let f16c_source = !result.floating_models.contains_key(implementation)
            && (arch, os) == native::LINUX_X86_64
            && llmlang_spg::target_scope(function).map_err(super::validation)? == native::LINUX_X86_64
            && llmlang_spg::supports_simd(&package.manifest.language_version)
            && primitives.len() == 2 && primitives.contains("cpu_supports") && primitives.contains("register_asm")
            && function["canonical_body"].as_str().or_else(|| super::unified_float::source(function)).is_some_and(super::float_verification::has_f16c_operations);
        let single_primitive = primitives.len() == 1;
        for primitive in primitives {
            let model = registry.contracts.get(implementation).filter(|entry| {
                (registry.target.arch.as_str(), registry.target.os.as_str()) == (arch, os)
                    && entry.primitive == primitive
                    && provided.as_str() == Some(entry.provided_contract_hash.as_str())
                    && !entry.outcomes.is_empty()
            });
            let mut row = json!({
                "kind": "primitive_conformance",
                "implementation_hash": implementation,
                "contract_hash": provided,
                "primitive": primitive,
                "target": target,
                "primitive_runtime_digest": runtime,
                "calls": calls,
            });
            // The wire reference is independent of the runtime and target.
            // Re-resolve the exact registration and bind those inputs only
            // in the recorded ADR-040 verification context.
            if let Some(name) = wrapper.filter(|name| llmlang_spg::primitive::hosted_signature(name).is_none()) {
                if (arch, os) != (registry.target.arch.as_str(), registry.target.os.as_str()) {
                    row["status"] = json!("UNSUPPORTED");
                    row["reason"] = json!("no toolchain primitive contract for this target");
                    result.missing.push(row.clone());
                } else {
                    let entry = llmlang_spg::primitive::registration(
                        name, provided.as_str().unwrap_or_default(),
                    ).map_err(super::validation)?;
                    // Language semantics alone never authorize native execution.
                    // Unified references use the legacy model preimage, while
                    // the boundary digest below binds the active wrapper.
                    let contract = provided.as_str().unwrap_or_default();
                    let supported = if llmlang_spg::primitive::source_signature(name).is_some() {
                        registry.source_model(name, contract, &entry).is_some()
                    } else {
                        name != "builtin__trap" || registry.reviewed_model(name, contract, &entry).is_some()
                    };
                    if !supported {
                        row["status"] = json!("UNSUPPORTED");
                        row["reason"] = json!("missing matching native primitive model");
                        result.missing.push(row.clone());
                        result.rows.push(row);
                        continue;
                    }
                    let (schema, model) = match llmlang_spg::primitive::errno_evidence(name) {
                        Some(model) => ("llmlang-libc-io-primitive/v1", model),
                        None if name == builtin::SYSCALL => (llmlang_spg::primitive::SYSCALL_I64_SCHEMA, entry),
                        None => (registry.schema.as_str(), entry),
                    };
                    let identity = hash(&(
                        schema, &target, implementation, &runtime,
                        &package.manifest.language_version,
                        &package.manifest.language_component_registry_digest, &model,
                    ))?;
                    row["primitive_contract_hash"] = json!(format!("sha256:{identity}"));
                    row["primitive_contract"] = model;
                    row["status"] = json!("ASSUMED");
                }
                result.rows.push(row);
                continue;
            }
            if let Some(entry) = model {
                let floating = single_primitive
                    && entry.effects.is_empty()
                    && entry.requires.is_empty()
                    && match entry.outcomes.as_slice() {
                        [Outcome::FloatingSquareRoot { .. }] => true,
                        [Outcome::SourceOperation { operation }] => {
                            builtin::source_operation(operation).is_some_and(|model| model.floating)
                        }
                        _ => false,
                    };
                let entry = serde_json::to_value(entry)?;
                let identity = hash(&(
                    &registry.schema,
                    &target,
                    implementation,
                    &runtime,
                    &package.manifest.language_version,
                    &package.manifest.language_component_registry_digest,
                    &entry,
                ))?;
                let identity = format!("sha256:{identity}");
                if floating {
                    let reference = llmlang_spg::primitive::reference(
                        &primitive, entry["provided_contract_hash"].as_str().expect("registered contract"),
                    ).map_err(super::validation)?;
                    result.floating_models.insert(
                        implementation,
                        json!({
                            "outcome": entry["outcomes"][0], "contract_hash": identity,
                            "primitive_reference": reference,
                        }),
                    );
                }
                row["primitive_contract_hash"] = json!(identity);
                row["primitive_contract"] = entry;
                row["status"] = json!("ASSUMED");
            } else {
                let scoped_model = if primitive == "c_import" {
                    Some(("llmlang-c-import-boundary/v1", json!({
                        "declaration": foreign.as_ref().expect("selected C import"),
                        "correspondence": "requires provider prototype and behavioral assumptions",
                    })))
                } else if primitive == "register_asm" {
                    Some(("llmlang-register-asm-boundary/v1", json!({
                        "correspondence": "requires instruction semantics and caller preconditions for the admitted register template",
                    })))
                } else if primitive == "cpu_supports" {
                    Some(("llmlang-cpu-supports-boundary/v1", json!({
                        "correspondence": "requires an accurate report of the current process's CPU capabilities",
                    })))
                } else if primitive == "unsafe_source" {
                    Some(("llmlang-unsafe-source-boundary/v1", json!({
                        "correspondence": "requires valid memory access and, for indirect calls, a live function with the declared C ABI",
                    })))
                } else if single_primitive && primitive.starts_with(atomic::PREFIX) {
                    atomic::primitive(package, function, (arch, os))?
                        .map(|operation| ("llmlang-atomic-primitive/v1", operation.evidence()))
                } else if single_primitive && primitive.starts_with(errno::PREFIX) {
                    errno::primitive(package, function, (arch, os))?
                        .map(|operation| ("llmlang-libc-io-primitive/v1", operation.evidence()))
                } else if single_primitive && host_thread::raw_name(&primitive) {
                    host_thread::primitive(package, function, (arch, os))?
                        .map(|operation| ("llmlang-host-thread-primitive/v1", operation.evidence()))
                } else {
                    None
                };
                if let Some((schema, entry)) = scoped_model {
                    let identity = hash(&(
                        schema,
                        &target,
                        implementation,
                        &runtime,
                        &package.manifest.language_version,
                        &package.manifest.language_component_registry_digest,
                        &entry,
                    ))?;
                    row["primitive_contract_hash"] = json!(format!("sha256:{identity}"));
                    row["primitive_contract"] = entry;
                    row["status"] = json!("ASSUMED");
                    if wrapper.is_some_and(super::completion_protocol::covers) {
                        row["completion_protocol"] = super::completion_protocol::selected(package, implementation, &row)?;
                    }
                    result.rows.push(row);
                    continue;
                }
                row["status"] = json!("UNSUPPORTED");
                row["reason"] =
                    json!("no toolchain primitive contract for this implementation and target");
                result.missing.push(row.clone());
            }
            result.rows.push(row);
        }
        // A source model supplies no provider outcome. Expand the entire
        // body, recording both exact runtime assumptions instead.
        if f16c_source {
            let boundaries = &result.rows[first_boundary..];
            if boundaries.len() == 2 && boundaries.iter().all(|row| row["status"] == "ASSUMED") {
                result.floating_models.insert(implementation, json!({
                    "source_assumptions": boundaries.iter().map(|row| &row["primitive_contract_hash"]).collect::<Vec<_>>(),
                    "platform_premise": super::proof_platform::Fact::LinuxX86_64GuardedFloating,
                }));
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_assumption_and_lowering_share_the_complete_review() -> Result<()> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/builtin");
        let (program, _) = crate::Server::load_snapshot(&root)?;
        let package = program.package();
        let (id, row) = package.tables["functions"].iter().find(|(_, row)| {
            super::super::unified_source::primitive_name(row).unwrap()
                == Some(llmlang_spg::primitive::SEQUENCE_LENGTH)
        }).unwrap();
        let reachable = BTreeSet::from([id.as_str()]);
        let facts = resolve(&package, &reachable, &BTreeMap::new(), native::LINUX_X86_64)?;
        let [fact] = facts.rows.as_slice() else { panic!("expected one primitive boundary") };
        assert_eq!(fact["status"], "ASSUMED");
        assert_eq!(fact["implementation_hash"], *id);
        let entry = &fact["primitive_contract"];
        assert_eq!(entry["outcomes"][0]["operation"], "len");
        let op = operation(row, native::LINUX_X86_64)?.unwrap();
        assert_eq!(op.arity, 1);
        let expr = op.lower(&syn::parse_quote!(entries));
        assert_eq!(quote::quote!(#expr).to_string(), quote::quote!(<[_]>::len(&(entries)[..])).to_string());
        let unsupported = resolve(&package, &reachable, &BTreeMap::new(), native::MACOS_AARCH64)?;
        assert_eq!(unsupported.missing.len(), 1);
        assert!(operation(row, native::MACOS_AARCH64)?.is_none());

        let name = entry["primitive"].as_str().unwrap();
        let contract = entry["provided_contract_hash"].as_str().unwrap();
        let mut review: Registry = serde_json::from_str(&review::selected().unwrap().unwrap().contracts)?;
        review.contracts.clear();
        assert!(review.source_model(name, contract, entry).is_none());
        review.contracts.insert("first".into(), serde_json::from_value(entry.clone())?);
        assert!(review.source_model(name, contract, entry).is_some());
        for (path, replacement) in [
            ("/effects", json!(["allocate"])),
            ("/outcomes/0/operation", json!("is_empty")),
        ] {
            let mut changed = entry.clone();
            *changed.pointer_mut(path).unwrap() = replacement;
            review.contracts.insert("second".into(), serde_json::from_value(changed)?);
            assert!(review.source_model(name, contract, entry).is_none());
        }
        Ok(())
    }

    #[test]
    fn floating_projection_separates_registrations_from_runtime_assumptions() {
        let registry = registry().unwrap();
        let (raw, registration) = registry.contracts.iter()
            .find(|(_, model)| model.primitive == "builtin__abs_f64").unwrap();
        let (guarded, provider) = registry.floating_providers.iter()
            .find(|(_, model)| matches!(model.outcome, Outcome::FloatingSquareRoot { .. })).unwrap();
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        });
        let edges = BTreeMap::from([(guarded.as_str(), provider.callees.iter().map(String::as_str).collect())]);
        for (implementation, contract, source) in [
            (raw, &registration.provided_contract_hash, "{ builtin__abs_f64(value) }"),
            (guarded, &provider.provided_contract_hash, "{ cpu_supports(); asm_xmm_u64() }"),
        ] {
            package.tables.get_mut("functions").unwrap().insert(implementation.clone(), json!({
                "impl_hash": implementation, "provided_contract_hash": contract,
                "arch": "x86_64", "os": "linux", "canonical_body": source,
            }));
        }
        let roots = BTreeSet::from([raw.as_str(), guarded.as_str()]);
        let boundaries = resolve(&package, &roots, &edges, native::LINUX_X86_64).unwrap();
        for (implementation, primitive) in [(raw, "builtin__abs_f64"), (guarded, "guarded_floating_provider")] {
            let model = &boundaries.floating_models[implementation.as_str()];
            let reference = model["primitive_reference"].as_str().unwrap();
            let assumption = model["contract_hash"].as_str().unwrap();
            let contract = package.tables["functions"][implementation]["provided_contract_hash"].as_str().unwrap();
            assert_eq!(llmlang_spg::primitive::resolve(reference, contract).unwrap(), primitive);
            assert!(llmlang_spg::primitive::resolve(assumption, contract).is_err());
            assert!(boundaries.rows.iter().any(|row| row["primitive_contract_hash"] == assumption));
        }
    }
}
