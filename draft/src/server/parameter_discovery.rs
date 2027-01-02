use super::run_timing::measure;
use super::{hash, invalid, missing, native, validation, Result, Server, ServerError};
use llmlang_spg::Package;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    scope: Scope,
    #[serde(default)]
    runtime_profile: Option<super::RuntimeProfile>,
    #[serde(default)]
    only_features: Option<Vec<String>>,
    parameters: Vec<Parameter>,
    #[serde(default)]
    target: Option<String>,
    #[serde(default = "page_size")]
    limit: usize,
    #[serde(default)]
    cursor: Option<String>,
}

fn page_size() -> usize {
    50
}

#[derive(Deserialize, Serialize)]
#[serde(untagged, deny_unknown_fields)]
enum Scope {
    Package { package_name: String },
    Snapshot { snapshot_id: String },
    Workspace { workspace_id: String, expected_revision: u64 },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Parameter {
    #[serde(rename = "type")]
    kind: TypeSelector,
    #[serde(default)]
    passing: Passing,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum TypeSelector {
    Descriptor { descriptor: Value },
    Name { name: String },
}

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
enum Passing {
    #[default]
    Any,
    Value,
    Shared,
    Exclusive,
}

// Field order defines the stable result order.
#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
struct Match<'a> {
    package_name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    binding_version: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    interface_name: Option<&'a str>,
    impl_hash: &'a str,
    function_signature_hash: &'a str,
    function_signature_content: &'a str,
    contract_hash: &'a str,
    // Unified private rows have an owning publication but no binding.
    // Keep the original ADR-054 sort keys above these additional pins.
    #[serde(skip_serializing_if = "Option::is_none")]
    version_hash: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    interface_hash: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    binding_target: Option<BindingTarget<'a>>,
    #[serde(skip_serializing_if="Option::is_none")]
    eligibility: Option<super::dependency_upgrade::effects::Eligibility>,
}

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
struct BindingTarget<'a> {
    arch: &'a str,
    os: &'a str,
}

// Retain decoded rows, never the answer to a query or a proof decision.
// The selection belongs to package.pb, outside the table scan.
struct Decoded {
    program: super::Program,
    scan: llmlang_spg::UnifiedScan,
    features: llmlang_spg::capabilities::FunctionFeatures,
}

// The SPG capture already limits compressed dumps. Bound the additional
// decoded payload independently, including highly compressible rows. This
// charge is compact JSON length, not an estimate of allocator overhead.
const MAX_SCANS: usize = 8;
const MAX_PAYLOAD: usize = 16 << 20;

struct Budget(usize);

impl std::io::Write for Budget {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.checked_sub(bytes.len()).ok_or_else(|| std::io::Error::other("scan budget"))?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

fn payload_charge(value: &impl Serialize, limit: usize) -> Option<usize> {
    let mut budget = Budget(limit);
    serde_json::to_writer(&mut budget, value).ok()?;
    Some(limit - budget.0)
}

#[derive(Default)]
pub(super) struct Scans(VecDeque<(usize, Arc<Decoded>)>);

impl Scans {
    fn get(&mut self, name: &str) -> Option<Arc<Decoded>> {
        let index = self.0.iter().position(|(_, entry)| entry.program.name == name)?;
        let item = self.0.remove(index)?;
        let entry = Arc::clone(&item.1);
        self.0.push_front(item);
        Some(entry)
    }

    fn insert(&mut self, entry: Decoded, charge: usize) {
        self.0.retain(|(_, old)| old.program.name != entry.program.name);
        let mut total = self.0.iter().map(|(size, _)| size).sum::<usize>() + charge;
        while self.0.len() >= MAX_SCANS || total > MAX_PAYLOAD {
            let Some((size, _)) = self.0.pop_back() else { return };
            total -= size;
        }
        self.0.push_front((charge, Arc::new(entry)));
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool { self.0.is_empty() }
}

impl Server {
    fn check_discovery_input(&self, active: &super::Program) -> Result<()> {
        let path = self.package_path(active)?;
        let check = || -> Result<()> {
            if path.join("package.json").try_exists()? {
                return Err(validation("ambiguous package metadata"));
            }
            let meta: super::UnifiedMetadata = super::read_object(&path.join("package.pb"))?;
            if meta.name != active.name || meta.selection != active.selection {
                return Err(validation("package metadata differs from the restored catalog"));
            }
            // Do not hold the lock over filesystem access or decoding. A
            // concurrent insertion can only displace a reusable parse.
            let previous = self.discovery_scans.lock().ok().and_then(|mut entries| entries.get(&active.name));
            if let Some(entry) = previous {
                if entry.program.same_stored_program(active)
                    && entry.scan.matches(&path, super::VERSIONS, &active.manifest).map_err(validation)?
                {
                    return entry.features.check_stored(&path).map_err(validation);
                }
            }
            let (package, capture) = measure("discovery", "decode tables and graph", || {
                llmlang_spg::UnifiedScan::load(&path, super::VERSIONS).map_err(validation)
            })?;
            let program = super::Program {
                unified: package.is_unified_profile(), name: meta.name, selection: meta.selection,
                manifest: package.manifest, tables: package.tables,
            };
            if !program.same_stored_program(active) {
                return Err(validation("active package differs from the restored catalog"));
            }
            let features = measure("discovery", "derive features", || program.feature_index())?;
            features.check_stored(&path).map_err(validation)?;
            if let Some(scan) = capture {
                // Exceeding the private reuse budget leaves this validated
                // search intact. Subsequent requests simply decode again.
                if let Some(charge) = payload_charge(&(&program, &features), MAX_PAYLOAD) {
                    if let Ok(mut entries) = self.discovery_scans.lock() {
                        entries.insert(Decoded { program, scan, features }, charge);
                    }
                }
            }
            Ok(())
        };
        check().map_err(|e| validation(format!("live publication {}: {}", active.name, e.message)))
    }

    pub(super) fn find_functions_by_parameter_types(&self, input: Value) -> Result<Value> {
        if ["target", "cursor", "runtime_profile", "only_features"].iter().any(|field| input.get(field).is_some_and(Value::is_null)) {
            return Err(invalid("discovery selectors cannot be null"));
        }
        let mut query: Query = serde_json::from_value(input)?;
        if !(1..=100).contains(&query.limit) {
            return Err(invalid("limit must be between 1 and 100"));
        }
        let target = match query.target.as_deref() {
            None => ("", ""),
            Some(name) => llmlang_spg::BUILD_TARGETS.iter().copied()
                .find(|(arch, os)| name.rsplit_once('-') == Some((*os, *arch)))
                .ok_or_else(|| invalid("unregistered build target"))?,
        };
        let program = match &query.scope {
            Scope::Package { package_name } => self.state.snapshots
                .get(&self.selection_key(Some(package_name), None)?)
                .ok_or_else(|| missing("unknown package"))?,
            Scope::Snapshot { snapshot_id } => self.state.snapshots
                .get(&self.selection_key(None, Some(snapshot_id))?)
                .ok_or_else(|| missing("unknown snapshot"))?,
            Scope::Workspace { workspace_id, expected_revision } => {
                let workspace = self.workspace(workspace_id)?;
                if workspace.revision != *expected_revision {
                    return Err(ServerError::new(
                        "StaleRevision", format!("current revision is {}", workspace.revision),
                    ));
                }
                &workspace.program
            }
        };

        let filtered = query.runtime_profile.is_some();
        if query.only_features.is_some() && !filtered {
            return Err(invalid("only_features requires runtime_profile and an exact target"));
        }
        if filtered {
            if !program.unified || query.target.is_none() {
                return Err(invalid("profile discovery requires a unified scope and exact target"));
            }
            if query.runtime_profile != Some(super::RuntimeProfile::Auto) {
                return Err(ServerError::new("UnsupportedProfile", "independent runtime requires an executable, not a provider library"));
            }
            if let Some(names) = &mut query.only_features {
                names.sort();
                llmlang_spg::capabilities::validate(names).map_err(invalid)?;
            }
            super::dependency_upgrade::effects::scalar_profile(target, &Default::default())?;
        }
        // A cached catalog can outlive a damaged or replaced publication.
        // Authenticate the live base and pinned providers before exposing
        // signatures, continuing a page or proving any candidate.
        let dependencies = measure("discovery", "live inputs", || {
            if program.unified {
                self.checked_unified_inputs(program, |input| self.check_discovery_input(input))
            } else {
                self.dependency_packages(program)
            }
        })?;
        // Resolve once so selectors, visible interfaces and continuation
        // tokens all describe the same exact dependency closure.
        let package = measure("discovery", "combine", || self.combine_selected(program, &dependencies))?;
        let version_hash = program.unified.then(|| Self::unified_version_hash(program)).transpose()?;
        let mut selectors = Vec::with_capacity(query.parameters.len());
        let mut named_types = None;
        for parameter in query.parameters {
            let descriptor = match parameter.kind {
                TypeSelector::Descriptor { descriptor } => descriptor,
                TypeSelector::Name { name } => {
                    if !llmlang_spg::structure::qualified_name(&name) {
                        return Err(invalid("a named type requires a qualified identifier"));
                    }
                    if named_types.is_none() {
                        let tables: Vec<_> = dependencies.values().map(|dependency| &dependency.tables).collect();
                        named_types = Some(super::changes::AuthoringCatalog::for_discovery(&program.package(), &tables)?);
                    }
                    named_types.as_ref().unwrap().discovery_type(&package, &name, target)?
                }
            };
            check_descriptor(&package, &descriptor)?;
            selectors.push((descriptor.to_string(), parameter.passing));
        }
        selectors.sort_unstable();
        let mut matches = Vec::new();
        if !filtered {
            for (implementation, function) in &program.tables["functions"] {
                if !llmlang_spg::target_matches(llmlang_spg::target_scope(function).map_err(validation)?, target)
                    || (query.target.is_none() && native::requires_platform(&program.name, function)?)
                {
                    continue;
                }
                if let Some((signature_hash, text)) = matching_signature(&package, function, &selectors) {
                    if let Some(contract) = function["provided_contract_hash"].as_str() {
                        matches.push(Match {
                            package_name: &program.name, binding_version: None, interface_name: None,
                            version_hash, interface_hash: None, binding_target: None,
                            impl_hash: implementation, function_signature_hash: signature_hash,
                            function_signature_content: text, contract_hash: contract, eligibility: None,
                        });
                    }
                }
            }
        }

        // Like the caller's public catalog, expose only the requester's and its
        // direct pinned dependencies' interfaces. The closure above resolves
        // the exact signature and type rows behind those interfaces.
        let mut catalogs = vec![(program, Self::native_catalog(program)?)];
        if program.unified {
            use llmlang_spg::unified_imports::{from_rows, ImportType};
            for import in from_rows(&program.tables["imports"], false).map_err(validation)? {
                if import.kind == ImportType::NativePackage {
                    let owner = *dependencies.get(&super::unified_key(&import.library))
                        .ok_or_else(|| missing("missing direct package dependency"))?;
                    catalogs.push((owner, Self::native_catalog(owner)?));
                }
            }
        } else {
            for (name, version) in &program.manifest.dependencies {
                let (_, owner) = self.dependency(name, version)?;
                catalogs.push((owner, Self::native_catalog(owner)?));
            }
        }
        // Reuse the pure inputs of the same borrowed owner across matches,
        // never the result of a binding, profile or proof decision.
        let views = super::publication::Views::new(self, program);
        for (owner, catalog) in &catalogs {
            let mut provider = None;
            for binding in catalog.values() {
                let ((arch, os), implementation) = match binding.select(target, &owner.tables["functions"]) {
                    Ok(selected) => selected,
                    Err(error) if matches!(error.code, "MissingImplementation" | "AmbiguousBinding") => continue,
                    Err(error) => return Err(error),
                };
                let function = &owner.tables["functions"][implementation];
                if query.target.is_none() && native::requires_platform(&owner.name, function)? {
                    continue;
                }
                if let Some((signature_hash, text)) = matching_signature(&package, function, &selectors) {
                    // Match the concrete parameters, but validate a deferred
                    // prototype against the supplying publication alone.
                    // A matching record in the requester cannot select it.
                    if owner.unified {
                        let interface = &owner.tables["interfaces"][&binding.pin.interface_hash];
                        if interface["function_signature_hash"] != signature_hash
                            && llmlang_spg::signature_bindings::check_binding(
                                provider.get_or_insert_with(|| owner.package()),
                                interface, function, Some(&binding.pin.version_hash), target,
                            ).is_err()
                        {
                            continue;
                        }
                    }
                    let eligibility = if filtered {
                        let published = !matches!(query.scope, Scope::Workspace{..}) || owner.name != program.name;
                        match views.during(|| super::dependency_upgrade::effects::eligible(
                            self, owner, implementation, &binding.pin, target,
                            query.only_features.as_deref(), published,
                        )) {
                            Ok(Some(result)) => Some(result),
                            Ok(None) => continue,
                            Err(error) if matches!(error.code, "UnsupportedProfile" | "VerificationFailed") => continue,
                            Err(error) => return Err(error),
                        }
                    } else { None };
                    matches.push(Match {
                        eligibility,
                        package_name: &owner.name,
                        binding_version: Some(&binding.version),
                        version_hash: owner.unified.then_some(&binding.pin.version_hash),
                        interface_hash: owner.unified.then_some(&binding.pin.interface_hash),
                        binding_target: owner.unified.then_some(BindingTarget { arch, os }),
                        interface_name: Some(&binding.pin.name),
                        impl_hash: implementation,
                        function_signature_hash: signature_hash,
                        function_signature_content: text,
                        contract_hash: &binding.pin.required_contract_hash,
                    });
                }
            }
        }

        measure("discovery", "sort and page", || {
            matches.sort_unstable();
            // Import pins are separate from a unified VersionHash. A repin
            // can leave this entire page (including every local hash) unchanged.
            // Retain the selected imports of each owner, including transitive ones.
            let fingerprint = if program.unified {
                let closure = dependencies.iter().map(|(id, owner)| {
                    Ok((id, owner.publication_inputs()?))
                }).collect::<Result<BTreeMap<_, _>>>()?;
                hash(&("llmlang-parameter-discovery/v3", &query.scope, program.publication_inputs()?,
                    closure, target, &query.runtime_profile, &query.only_features, &selectors, &matches))?
            } else {
                hash(&("llmlang-parameter-discovery/v1", &query.scope, target, &selectors))?
            };
            let offset = match query.cursor {
                None => 0,
                Some(cursor) => {
                    let offset = cursor.split_once('.').and_then(|(offset, _)| offset.parse::<usize>().ok())
                        .filter(|offset| *offset > 0)
                        .ok_or_else(|| invalid("invalid discovery cursor"))?;
                    if cursor != page_cursor(&fingerprint, offset)? {
                        return Err(invalid("cursor does not match this discovery query"));
                    }
                    offset
                }
            };
            if offset != 0 && offset >= matches.len() {
                return Err(invalid("discovery cursor is outside the result range"));
            }
            let end = (offset + query.limit).min(matches.len());
            let mut result = json!({"matches": &matches[offset..end]});
            if end < matches.len() {
                result["next_cursor"] = json!(page_cursor(&fingerprint, end)?);
            }
            Ok(result)
        })
    }
}

fn page_cursor(fingerprint: &str, offset: usize) -> Result<String> {
    Ok(format!("{offset}.{}", hash(&(fingerprint, offset))?))
}

fn check_descriptor(package: &Package, kind: &Value) -> Result<()> {
    // ADR-077 requires the consumer's second slot. A synthetic unary
    // signature cannot validate this selector. Check only the descriptor
    // here and resolve both pins on the actual concrete candidate below.
    if let Some(inner) = kind.get("callable") {
        if package.is_unified_profile()
            && package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            && inner.is_object()
            && llmlang_spg::checked_callback::requirement(kind).is_ok_and(|pin| pin.is_some())
        {
            return Ok(());
        }
        return Err(invalid("expected an exact checked callable descriptor"));
    }
    if kind.get("borrow").is_some()
        || kind.as_str().is_some_and(|name| name.starts_with('&'))
        // Only the direct C function pointer grammar admits pinned
        // Structure<record:layout> operands. Keep the outer signature
        // edition check and reject authored names and nested aliases.
        || !(descriptor_shape(kind) || llmlang_spg::callback_records(kind).next().is_some())
    {
        return Err(invalid("expected a canonical type descriptor without an outer borrow"));
    }
    let signature = json!({"parameters": [{"name": "arg", "type": kind}], "result": "Unit"});
    let text = llmlang_spg::function_signature_text(&signature).map_err(|error| invalid(error.to_string()))?;
    let parsed = llmlang_spg::parse_function_signature(&package.manifest, &text)
        .map_err(|error| invalid(error.to_string()))?;
    if package.is_unified_profile() {
        parsed.check_unified_size_types().map_err(|error| invalid(error.to_string()))?;
    }
    Ok(())
}

fn descriptor_shape(kind: &Value) -> bool {
    match kind {
        Value::String(name) => {
            let name = legacy_borrow(name).map_or(name.as_str(), |(inner, _)| inner);
            // Quoted signature descriptors can contain spaces and array
            // separators. Parse the complete annotation, retaining its
            // original spelling as the match key (including nested types).
            if name.contains([' ', ';']) {
                return llmlang_spg::canonical_ast::parse_unified_body_type_annotation_in(name, &[])
                    .and_then(|ty| ty.unified_annotation()).is_ok_and(|canonical| canonical == name);
            }
            let name = name.strip_prefix('[').and_then(|name| name.strip_suffix(']')).unwrap_or(name);
            name.as_bytes().first().is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
                && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_.:<>-,".contains(&byte))
                && argument_lists(name)
                && !name.contains("Structure<") && !name.contains("Enum<")
        }
        Value::Array(items) => items.iter().all(descriptor_shape),
        Value::Object(fields) if fields.contains_key("borrow") => fields.len() == 2
            && matches!(kind["borrow"].as_str(), Some("shared" | "exclusive"))
            && descriptor_shape(&kind["type"]),
        Value::Object(fields) if fields.len() == 1 => fields.iter().all(|(key, value)| match key.as_str() {
            "constant_hash" | "struct_impl_hash" | "type_hash" => value.as_str()
                .is_some_and(|hash| llmlang_spg::check_hash(hash).is_ok()),
            "slice" => value == "U8",
            "result" => value.as_array().is_some_and(|items| items.len() == 2 && items.iter().all(descriptor_shape)),
            "option" => descriptor_shape(value),
            "managed_region" => llmlang_spg::managed_read_type(kind).is_ok(),
            _ => false,
        }),
        _ => false,
    }
}

// The signature reader balances brackets but otherwise preserves bare
// descriptors verbatim. Check list boundaries here without resolving type
// variables, normalizing spellings or assigning arities to opaque names.
fn argument_lists(name: &str) -> bool {
    let mut stack = Vec::new();
    let mut start = 0;
    let mut closed = false;
    for (i, delimiter) in name.match_indices(['<', ',', '>']) {
        let atom = &name[start..i];
        // An argument is either a nonempty atom or one completed application.
        if atom.is_empty() != closed {
            return false;
        }
        match delimiter {
            "<" => {
                if closed {
                    return false;
                }
                stack.push((atom, 1usize));
            }
            "," => {
                let Some((_, count)) = stack.last_mut() else { return false };
                *count += 1;
            }
            _ => {
                let Some((constructor, count)) = stack.pop() else { return false };
                if (constructor == "Option" && count != 1) || (constructor == "Result" && count != 2) {
                    return false;
                }
            }
        }
        closed = delimiter == ">";
        start = i + 1;
    }
    stack.is_empty() && (start == 0 || (closed && start == name.len()))
}

fn matching_signature<'a>(
    package: &'a Package, function: &'a Value, selectors: &[(String, Passing)],
) -> Option<(&'a str, &'a str)> {
    let signature_hash = function["function_signature_hash"].as_str()?;
    let text = package.tables["function_signatures"].get(signature_hash)?["function_signature_content"].as_str()?;
    let signature = package.function_signature(function).ok()?.typed;
    let parameters = signature["parameters"].as_array()?;
    if signature.get("type_parameters").is_some()
        || parameters.len() != selectors.len()
        || !resolved_signature_pins(package, &signature)
    {
        return None;
    }

    let mut counts = BTreeMap::<_, [usize; 3]>::new();
    for parameter in parameters {
        let kind = &parameter["type"];
        let (key, mode) = match kind.get("borrow") {
            Some(mode) if mode == "shared" => (kind["type"].to_string(), 1),
            Some(mode) if mode == "exclusive" => (kind["type"].to_string(), 2),
            Some(_) => return None,
            None => match kind.as_str().and_then(legacy_borrow) {
                Some((inner, mode)) => (json!(inner).to_string(), mode),
                None => (kind.to_string(), 0),
            },
        };
        counts.entry(key).or_default()[mode] += 1;
    }
    // Match explicit modes first. An unconstrained selector can then consume
    // any remaining position of that type without stealing a constrained one.
    for (kind, passing) in selectors.iter().rev() {
        let available = counts.get_mut(kind)?;
        let index = match passing {
            Passing::Value => 0,
            Passing::Shared => 1,
            Passing::Exclusive => 2,
            Passing::Any => available.iter().position(|count| *count > 0)?,
        };
        available[index] = available[index].checked_sub(1)?;
    }
    Some((signature_hash, text))
}

fn legacy_borrow(kind: &str) -> Option<(&str, usize)> {
    if let Some(inner) = kind.strip_prefix("&mut ") {
        return Some((inner, 2));
    }
    kind.strip_prefix('&').map(|inner| (inner, 1))
}

fn resolved_signature_pins(package: &Package, value: &Value) -> bool {
    if value.get("callable").is_some() {
        let Ok(Some(pin)) = llmlang_spg::checked_callback::requirement(value) else { return false };
        return package.tables["contracts"].get(&pin.required_contract_hash)
            .is_some_and(|row| row["contract_kind"] == "function")
            && package.function_signature(&json!({"function_signature_hash":pin.signature_hash}))
                .is_ok_and(|inner| inner.typed.get("type_parameters").is_none()
                    && inner.typed["parameters"].as_array().is_some_and(|params| params.len() == 1)
                    && resolved_signature_pins(package, &inner.typed));
    }
    if value.get("managed_region").is_some() {
        return llmlang_spg::managed_read_type(value).ok().flatten().is_some_and(|handle| {
            package.tables["contracts"].contains_key(handle.domain)
                && package.tables["structures"].contains_key(handle.record)
        });
    }
    match value {
        Value::Object(fields) => fields.iter().all(|(name, child)| {
            let table = match name.as_str() {
                "struct_impl_hash" => "structures",
                "type_hash" => "structure_types",
                "constant_hash" => "constants",
                _ => return resolved_signature_pins(package, child),
            };
            child.as_str()
                .and_then(|pin| package.tables[table].get(pin))
                .is_some_and(|row| table != "constants" || row["canonical_declaration"]["kind"] == "enum")
        }),
        Value::Array(items) => items.iter().all(|value| resolved_signature_pins(package, value)),
        Value::String(_) => llmlang_spg::callback_records(value).all(|(record, layout)| {
            package.tables["structures"].contains_key(record)
                && package.tables["structure_layouts"].get(layout)
                    .is_some_and(|row| row["struct_impl_hash"] == record)
        }),
        _ => true,
    }
}

#[test]
fn scan_payload_budget_counts_escaped_and_nested_data() {
    let rows = json!([{"text": r"a\b\c", "items": [[null], [true], [12]]}]);
    let bytes = serde_json::to_vec(&rows).unwrap().len();
    assert_eq!(payload_charge(&rows, bytes), Some(bytes));
    assert_eq!(payload_charge(&rows, bytes - 1), None);
}

#[test]
fn discovery_requires_both_callback_pins_and_the_corresponding_layout() {
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: BTreeMap::new(),
    }).as_unified_profile().unwrap();
    let signature = package.stage_function_signature(&json!({
        "parameters":[{"name":"x","type":"I32"}],"result":"I32"
    })).unwrap();
    let contract = "a".repeat(64);
    let selector = json!({"callable":{"signature_hash":signature,"required_contract_hash":contract}});
    check_descriptor(&package, &selector).unwrap();
    assert!(!resolved_signature_pins(&package, &selector));
    // Isolate membership checks. Full row admission runs in the MCP test.
    let contracts = package.tables.get_mut("contracts").unwrap();
    contracts.insert(contract.clone(), json!({"contract_kind":"structure"}));
    assert!(!resolved_signature_pins(&package, &selector));
    package.tables.get_mut("contracts").unwrap().insert(contract, json!({"contract_kind":"function"}));
    assert!(resolved_signature_pins(&package, &selector));
    package.tables.get_mut("function_signatures").unwrap().remove(&signature);
    assert!(!resolved_signature_pins(&package, &selector));

    let record = "b".repeat(64);
    let layout = "c".repeat(64);
    let descriptor = json!(format!("CFunction<I32,Structure<{record}:{layout}>>"));
    check_descriptor(&package, &descriptor).unwrap();
    package.tables.get_mut("structures").unwrap().insert(record.clone(), json!({}));
    let layouts = package.tables.get_mut("structure_layouts").unwrap();
    layouts.insert(layout.clone(), json!({"struct_impl_hash":"d".repeat(64)}));
    assert!(!resolved_signature_pins(&package, &descriptor));
    package.tables.get_mut("structure_layouts").unwrap().insert(layout, json!({"struct_impl_hash":record}));
    assert!(resolved_signature_pins(&package, &descriptor));
    package.tables.get_mut("structures").unwrap().remove(&record);
    assert!(!resolved_signature_pins(&package, &descriptor));
}
