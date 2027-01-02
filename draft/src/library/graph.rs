pub mod scheduling;

use super::{
    content_hash, invalid, open_dump, read_frame, read_index, read_package_manifest, Manifest, Package,
    Result, HEADER, MAGIC, TABLES,
};
use super::canonical_ast::PackageCall;
use super::graph_membership::StructureBindingRoot;
use super::record::WireProfile;
use super::structure_layout::{ExactLayout, TargetAbiProfile};
use serde::Deserialize;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

macro_rules! profile_pattern {
    () => { _ };
    ($profile:ident) => { WireProfile::$profile };
}

macro_rules! rows {
    ($($table:literal $(/ $profile:ident)? => $name:ident { $($field:ident: $type:ty),* $(,)? }),* $(,)?) => {
        $(#[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name { $(pub $field: $type),* })*

        #[derive(Debug)]
        pub enum Row {
            $($name($name)),*,
            /// The unified IMPORTS row (specification section 4.2): the
            /// canonical flat import keyed by its `(library, type)` storage
            /// key.
            UnifiedImport(super::unified_imports::Import),
            UnifiedInterface(super::semantic_identity::UnifiedInterface),
            /// The unified FUNCTIONS row (section 4.3): the canonical
            /// seven-member `SemanticFunction` logical row whose identity the
            /// admission re-derives.
            UnifiedFunction(super::semantic_identity::SemanticFunction),
            /// The unified VERSIONS row (section 4.4): the self-verifying
            /// version hash over the carried selected-manifest projection.
            SelectedVersion(super::record::SelectedVersionRow),
            /// The unified STATIC_VARIABLES row (section 4.6): the four
            /// required columns whose package-bound identity admission
            /// recomputes (U-SV-2, U-SV-5).
            StaticVariable(super::record::StaticVariableRow),
        }

        impl Row {
            fn parse(profile: WireProfile, table: &str, value: Value) -> Result<Self> {
                if table == "contract_rules" {
                    super::function_case::check_row(table, &value, profile == WireProfile::Unified)?;
                    super::capabilities::check_rule(&value, profile == WireProfile::Unified)?;
                    super::record::validate_staged_scheduling_rule(&value)?;
                }
                if profile == WireProfile::Unified {
                    let fields = value.as_object()
                        .ok_or_else(|| invalid("record content must be an object"))?;
                    // An omitted optional column has no explicit null encoding.
                    if let Some((name, _)) = fields.iter().find(|(_, value)| value.is_null()) {
                        return Err(invalid(format!("{table}: null column {name}")));
                    }
                    super::record::validate_hash_columns(table, fields)?;
                    return Self::parse_unified(table, value);
                }
                if table == "verification_runs" {
                    super::record::validate_run_metrics(&value)?;
                }
                Ok(match (table, profile) {
                    $(($table, profile_pattern!($($profile)?)) => Self::$name(serde_json::from_value(value)
                        .map_err(|error| invalid(format!("{table}: {error}")))?),)*
                    _ => return Err(invalid(format!("unknown SPG table {table}"))),
                })
            }

            /// Parse one unified-profile row. Profile-specific tables use
            /// their dedicated unified row shapes (rules R-3 and R-5); the
            /// exact structure family applies for every edition (section
            /// 4.7); the remaining tables keep their historical shapes and
            /// validators unchanged.
            fn parse_unified(table: &str, value: Value) -> Result<Self> {
                let row = |error: serde_json::Error| invalid(format!("{table}: {error}"));
                Ok(match table {
                    "contract_rules" => Self::ContractRule(serde_json::from_value(value).map_err(row)?),
                    "imports" => Self::UnifiedImport(serde_json::from_value(value).map_err(row)?),
                    "interfaces" => Self::UnifiedInterface(serde_json::from_value(value).map_err(row)?),
                    "functions" => Self::UnifiedFunction(serde_json::from_value(value).map_err(row)?),
                    "versions" => Self::SelectedVersion(serde_json::from_value(value).map_err(row)?),
                    "static_variables" => Self::StaticVariable(serde_json::from_value(value).map_err(row)?),
                    _ => Self::parse(WireProfile::V16, table, value)?,
                })
            }
        }
    };
}

rows! {
    "versions" => Version { version_hash: String, version: String, binding_hash: String },
    "interfaces" => Interface {
        interface_hash: String, name: String, public_contract_hash: String,
    },
    "exports" => Export { version_hash: String, interface_hash: String, declaration: Value },
    "imports" => Import { import_hash: String, provider: Value },
    "functions" => Function {
        impl_hash: String, function_signature_hash: String, canonical_body: Option<Value>, c_import: Option<Value>,
        provided_contract_hash: String,
        arch: String, os: String,
    },
    "function_signatures" => SignatureRow { function_signature_hash: String, function_signature_content: String },
    "contracts" => Contract {
        contract_hash: String, contract_kind: String,
        state_signature: Option<Value>,
        user_request_texts: Vec<String>, review_records: Vec<Value>,
    },
    "constants" => Constant {
        constant_hash: String, name: String, canonical_declaration: Value,
    },
    "contract_rules" => ContractRule {
        contract_hash: String, rule_hash: String, kind: String,
        error_label: Option<String>, predicate: Option<Value>, check_boundary: Option<Value>, allowed_features: Option<Vec<String>>,
    },
    "bindings" => Binding { version_hash: String, interface_hash: String, arch: String, os: String, impl_hash: String },
    "structures" / V15 => Structure {
        struct_impl_hash: String, type_hash: String, contract_hash: Option<String>, canonical_declaration: Value,
    },
    "structures" / V16 => ExactStructure {
        struct_impl_hash: String, identity_hash: String, contract_hash: Option<String>,
        canonical_declaration: Value,
    },
    "structure_types" / V15 => StructureType {
        type_hash: String, identity_hash: String, aggregate_kind: String,
        ordered_member_types: Vec<Value>,
    },
    "structure_types" / V16 => ExactStructureType { type_hash: String, layout_hash: String },
    "structure_layouts" / V15 => StructureLayout {
        layout_hash: String, type_hash: String, target_abi_profile: Value, layout_descriptor: Value,
    },
    "structure_layouts" / V16 => ExactStructureLayout {
        layout_hash: String, struct_impl_hash: String, target_abi_profile: TargetAbiProfile,
        layout_descriptor: Value,
    },
    "structure_bindings" / V15 => StructureBinding {
        version_hash: String, name: String, struct_impl_hash: String,
        arch: Option<String>, os: Option<String>,
    },
    "structure_bindings" / V16 => ExactStructureBinding {
        version_hash: String, structure_name: String, target_abi_profile: TargetAbiProfile,
        type_hash: String,
    },
    "verification_obligations" => VerificationObligation {
        obligation_hash: String, kind: String, caller_impl_hash: String,
        callee_impl_hash: Option<String>, struct_impl_hash: Option<String>,
        public_contract_hash: Option<String>, caller_required_contract_hash: Option<String>,
        verification_context_hash: String,
    },
    "verification_runs" => VerificationRun {
        run_id: String, obligation_hash: String, status: String, toolchain_digest: String,
        checked_at: String, certificate: Option<super::VerificationCertificate>,
        certificate_size_bytes: Option<String>, solver_cpu_ns: Option<String>,
        certificate_cpu_ns: Option<String>,
    },
}

/// An immutable decoded row, shared by graphs that contain the same table and Content Hash.
#[derive(Debug)]
pub struct Object {
    pub table: &'static str,
    pub content_hash: String,
    pub storage_key: String,
    pub row: Row,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Relation {
    Version,
    /// A unified publication selects this row. This is a navigation edge,
    /// separate from semantic dependencies and the reverse version stamp.
    SelectedMember,
    Interface,
    Implementation,
    PublicContract,
    ProvidedContract,
    Signature,
    Import,
    RequiredContract,
    OwningContract,
    ManagedDomain,
    Structure,
    StructureType,
    StructureLayout,
    Constant,
    Caller,
    Callee,
    Obligation,
}

#[derive(Debug, Clone, Copy)]
struct Edge {
    relation: Relation,
    target: usize,
}

/// A package and the graphs supplied for its declared dependency pins.
#[derive(Debug)]
pub struct Graph {
    pub manifest: Manifest,
    objects: Vec<Arc<Object>>,
    by_table: BTreeMap<&'static str, BTreeMap<String, usize>>,
    primary: BTreeMap<(&'static str, Vec<String>), usize>,
    outgoing: Vec<Vec<Edge>>,
    incoming: Vec<Vec<Edge>>,
    calls: Vec<Vec<(usize, usize)>>,
    /// Semantic call references per function row: exact callee and
    /// required-contract pairs pinned by admitted bodies. Verification
    /// obligations contribute to `calls` but never to this list, so the
    /// publication membership (ADR-075) follows semantic references only.
    call_references: Vec<Vec<(usize, usize)>>,
    // Keep the slot and prototype together. Separate import, interface and
    // contract edges cannot recover their pairing for a multi-call body.
    package_references: Vec<BTreeSet<PackageCall>>,
    /// The admitted unified IMPORTS table is the sole source of import
    /// declarations for the publication projection.
    unified_imports: Vec<super::unified_imports::Import>,
    /// Whether the graph was built from a unified-profile package (plan
    /// items 034+). The unified profile stores the exact structure family
    /// for every edition (specification section 4.7), so admission admits
    /// the exact layouts regardless of the edition.
    unified: bool,
    c_structure_layouts: BTreeMap<String, super::RecordLayout>,
    exact_structure_layouts: BTreeMap<String, ExactLayout>,
    // A checked by-value operation consumes an admitted ABI layout even when
    // its nominal signature and body do not contain the layout hash.
    checked_record_layouts: BTreeMap<String, String>,
    shared_signatures: BTreeMap<usize, BTreeSet<String>>,
}

impl Function {
    fn foreign(&self) -> Result<Option<super::c_abi::ForeignFunctionBody>> {
        self.canonical_body.as_ref().map(super::c_abi::foreign_body).transpose().map(Option::flatten)
    }

    fn is_foreign(&self) -> bool {
        self.c_import.is_some() || self.canonical_body.as_ref().is_some_and(|body| body.get("foreign").is_some())
    }
}

impl Graph {
    /// Resolve the System V layout of an admitted C record type.
    pub fn c_structure_layout(&self, type_hash: &str) -> Option<&super::RecordLayout> {
        self.c_structure_layouts.get(type_hash)
            .or_else(|| self.exact_structure_type(type_hash).map(|(_, layout)| layout.geometry()))
    }

    /// The layout required by this implementation's operand check. This is
    /// distinct from a layout pin already committed by the implementation.
    pub fn checked_record_layout(&self, implementation: &str) -> Option<&ExactLayout> {
        self.checked_record_layouts.get(implementation)
            .map(|hash| &self.exact_structure_layouts[hash])
    }

    /// Resolve an exact, admitted layout and its target ABI.
    pub fn exact_structure_layout(&self, layout_hash: &str) -> Option<&ExactLayout> {
        self.exact_structure_layouts.get(layout_hash)
    }

    /// Select in this publication's admitted layouts, before linking owners.
    pub fn select_declaration_layout(
        &self, tables: &super::Tables, declaration: &str, profile: &TargetAbiProfile,
    ) -> Result<&ExactLayout> {
        super::structure_layout::select_declaration_layout(
            tables, &self.exact_structure_layouts, declaration, profile,
        )
    }

    /// Resolve an exact signature type without reselecting a record by name.
    pub fn exact_structure_type(&self, type_hash: &str) -> Option<(&ExactStructure, &ExactLayout)> {
        let ty = self.get("structure_types", &[type_hash])?;
        let Row::ExactStructureType(ty) = &ty.object().row else {
            return None;
        };
        let layout = self.exact_structure_layout(&ty.layout_hash)?;
        let declaration = self.get("structures", &[layout.declaration_hash()])?;
        let Row::ExactStructure(declaration) = &declaration.object().row else {
            return None;
        };
        Some((declaration, layout))
    }

    /// Resolve a published structure binding by its entire primary key.
    pub fn structure_binding(
        &self, version: &str, name: &str, profile: &TargetAbiProfile,
    ) -> Option<Node<'_>> {
        self.get("structure_bindings", &[version, name, &profile.abi, &profile.version.to_string()])
            .filter(|node| matches!(node.object().row, Row::ExactStructureBinding(_)))
    }

    /// Distinguish a private declaration from a public name bound only
    /// on another ABI. Exact binding keys start with (version, name).
    pub fn has_structure_binding(&self, version: &str, name: &str) -> bool {
        self.primary.range(("structure_bindings", vec![version.into(), name.into()])..)
            .next().is_some_and(|(_, &index)| {
                matches!(&self.objects[index].row, Row::ExactStructureBinding(row)
                    if row.version_hash == version && row.structure_name == name)
            })
    }

    /// Type names deferred to a supplying interface's selected target.
    pub fn signature_structure_names(&self, signature: &str) -> impl Iterator<Item = &str> {
        self.get("function_signatures", &[signature])
            .and_then(|node| self.shared_signatures.get(&node.index))
            .into_iter().flatten().map(String::as_str)
    }

    /// Staged roots have no stamped STRUCTURE_BINDINGS rows for the layout
    /// reader to check yet. Apply its physical field rule to each selected root.
    pub(crate) fn check_structure_root(
        &self, name: &str, profile: &TargetAbiProfile, ty: &str,
    ) -> Result<()> {
        if !self.unified {
            return Ok(());
        }
        let (declaration, layout) = self.exact_structure_type(ty)
            .ok_or_else(|| invalid("missing selected structure binding type"))?;
        if layout.target_abi_profile() != profile || declaration.canonical_declaration["name"] != name {
            return Err(invalid(format!("inconsistent structure binding for {name} on {}", profile.abi)));
        }
        super::structure_layout::check_bound_fields(&declaration.struct_impl_hash, |pin| {
            let Some(Row::ExactStructure(record)) = self.get("structures", &[pin])
                .map(|node| &node.object().row) else {
                return Err(invalid("missing selected structure declaration"));
            };
            Ok(Cow::Owned(serde_json::from_value(record.canonical_declaration.clone())?))
        })
    }

    /// Validate the same target-specific prototype both before and after
    /// stamping. The caller supplies either selected tuples or this version's
    /// binding index. Unselected declarations never participate in lookup.
    pub(crate) fn check_bound_implementation<'a>(
        &self,
        interface: &super::semantic_identity::UnifiedInterface,
        function: &super::semantic_identity::SemanticFunction,
        target: (&str, &str),
        select: impl Fn(&str, &TargetAbiProfile) -> Option<&'a str>,
    ) -> Result<()> {
        if interface.function_signature_hash == function.function_signature_hash {
            // Every implementation signature is checked for concrete types
            // independently of its binding, including unbound functions.
            return Ok(());
        }
        let common = self.retained_signature(&interface.function_signature_hash, "missing interface signature")?;
        if super::signature_bindings::names(&common)?.is_empty() {
            return Err(invalid(format!(
                "binding for {} requires signature {}, implementation {} has {}",
                interface.name, interface.function_signature_hash, function.impl_hash, function.function_signature_hash,
            )));
        }
        let profile = TargetAbiProfile::for_native_target(target)?;
        let concrete = self.retained_signature(&function.function_signature_hash, "missing implementation signature")?;
        super::signature_bindings::check_implementation_with(&common, &concrete, |name| {
            let bad = || invalid(format!("missing or inconsistent structure binding for {name} on {target:?}"));
            let ty = select(name, &profile).ok_or_else(bad)?;
            let (declaration, layout) = self.exact_structure_type(ty).ok_or_else(bad)?;
            // Exact name, ABI and field checks precede this lookup in
            // check_structure_root or stamped structure row admission.
            Ok(super::signature_bindings::ResolvedStructure {
                struct_impl_hash: declaration.struct_impl_hash.clone(),
                layout_hash: layout.layout_hash().into(),
                type_hash: ty.into(),
            })
        })?;
        Ok(())
    }

    /// Validate the layouts reachable from a build's selected signature and body type pins.
    pub fn check_exact_type_layouts<'a>(
        &self,
        roots: impl IntoIterator<Item = (&'a str, String)>,
    ) -> Result<()> {
        let layouts = roots.into_iter().map(|(pin, path)| {
            let (_, layout) = self.exact_structure_type(pin)
                .ok_or_else(|| invalid(format!("missing exact structure type {pin} selected by {path}")))?;
            Ok((layout.layout_hash(), path))
        }).collect::<Result<Vec<_>>>()?;
        super::structure_layout::check_layout_closure(layouts, |hash| self.exact_structure_layout(hash))
    }

    /// Traverse all objects, including the selected dependencies.
    pub fn objects(&self) -> impl Iterator<Item = Node<'_>> {
        (0..self.objects.len()).map(|index| Node { graph: self, index })
    }

    /// Visit just the requested tables in the same order as objects().
    /// The table index itself orders records by content hash.
    pub(super) fn objects_in_tables(&self, tables: &[&str]) -> impl Iterator<Item = Node<'_>> {
        let mut indices: Vec<_> = tables.iter().filter_map(|table| self.by_table.get(table))
            .flat_map(|rows| rows.values().copied()).collect();
        indices.sort_unstable();
        indices.into_iter().map(|index| Node { graph: self, index })
    }

    /// Look up an object by its schema primary key, in declared column order.
    pub fn get(&self, table: &str, key: &[&str]) -> Option<Node<'_>> {
        let index = *self
            .primary
            .get(&(table, key.iter().map(|part| (*part).into()).collect()))?;
        Some(Node { graph: self, index })
    }

    /// Look up an object by the Content Hash recorded in its table index.
    pub fn by_content_hash(&self, table: &str, hash: &str) -> Option<Node<'_>> {
        let index = *self.by_table.get(table)?.get(hash)?;
        Some(Node { graph: self, index })
    }
}

#[derive(Clone, Copy)]
pub struct Node<'a> {
    graph: &'a Graph,
    index: usize,
}

impl<'a> Node<'a> {
    pub fn object(self) -> &'a Arc<Object> {
        &self.graph.objects[self.index]
    }

    pub fn outgoing(self) -> impl Iterator<Item = (Relation, Self)> + 'a {
        self.links(&self.graph.outgoing[self.index])
    }

    /// Apply the same scope rule to selected and version-stamped bindings,
    /// including ordinary signatures that need no prototype substitution.
    pub(crate) fn check_binding_scope(self, target: (&str, &str)) -> Result<()> {
        if !super::valid_function_target(target.0, target.1) {
            return Err(invalid("bindings: unregistered architecture or OS target"));
        }
        let row = &self.object().row;
        let (arch, os) = match row {
            Row::Function(f) => (&f.arch, &f.os),
            Row::UnifiedFunction(f) => (&f.arch, &f.os),
            _ => unreachable!("function table"),
        };
        if super::source_member(target.0, target.1)
            && !matches!(row, Row::UnifiedFunction(f)
                if arch.is_empty() && (os == target.1 || (os.is_empty()
                    && f.canonical_body["body"]["kind"] == "generic_vector_extend")))
        {
            return Err(invalid("unsupported source binding or mismatched member"));
        }
        if !super::target_matches((arch, os), target) {
            return Err(invalid(format!(
                "binding scope {target:?} must preserve function {} scope ({arch:?}, {os:?})",
                self.object().storage_key,
            )));
        }
        Ok(())
    }

    /// Exact callee and required-contract pairs recorded for this function.
    pub fn calls(self) -> impl Iterator<Item = (Self, Self)> + 'a {
        self.graph.calls[self.index]
            .iter()
            .map(move |&(callee, contract)| {
                (
                    Self {
                        graph: self.graph,
                        index: callee,
                    },
                    Self {
                        graph: self.graph,
                        index: contract,
                    },
                )
            })
    }

    /// Admitted call references of this function: the exact callee and
    /// required-contract pairs pinned by its own admitted body. Unlike
    /// [`Node::calls`], the pairs contributed by call-compatibility
    /// verification obligations are absent, so a membership closure over
    /// these references is independent of the verification history (ADR-075).
    pub fn call_references(self) -> impl Iterator<Item = (Self, Self)> + 'a {
        self.graph.call_references[self.index]
            .iter()
            .map(move |&(callee, contract)| {
                (
                    Self {
                        graph: self.graph,
                        index: callee,
                    },
                    Self {
                        graph: self.graph,
                        index: contract,
                    },
                )
            })
    }

    /// Exact requirements of this unified row, before provider selection.
    /// The originating row distinguishes executable and proof-only uses.
    pub fn package_references(self) -> &'a BTreeSet<PackageCall> {
        &self.graph.package_references[self.index]
    }

    pub fn incoming(self) -> impl Iterator<Item = (Relation, Self)> + 'a {
        self.links(&self.graph.incoming[self.index])
    }

    fn links(self, edges: &'a [Edge]) -> impl Iterator<Item = (Relation, Self)> + 'a {
        edges.iter().map(move |edge| {
            (
                edge.relation,
                Self {
                    graph: self.graph,
                    index: edge.target,
                },
            )
        })
    }
}

/// Previously loaded objects are only a cache. Declared dependencies participate in resolution.
#[derive(Default)]
pub struct GraphLoadOptions<'a> {
    pub previous: Option<&'a Graph>,
    /// Verified graphs keyed by package name and selected binding version.
    pub dependencies: BTreeMap<(&'a str, &'a str), &'a Graph>,
    /// The owning package name of admission (U-SV-5). The unified
    /// STATIC_VARIABLES identity binds it explicitly; it is never inferred
    /// from a directory name. A unified package with static variables and
    /// no supplied name fails closed.
    pub package_name: Option<&'a str>,
}

pub fn load_graph(
    path: &Path,
    supported_versions: &[&str],
    options: GraphLoadOptions<'_>,
) -> Result<Graph> {
    let (manifest, profile) = read_package_manifest(path, supported_versions)?;
    let mut graph = Graph::empty(manifest);
    if profile == WireProfile::Unified {
        graph.unified = true;
    }

    let mut dependencies = Vec::new();
    for (name, version) in &graph.manifest.dependencies {
        let dependency = options
            .dependencies
            .get(&(name.as_str(), version.as_str()))
            .copied()
            .ok_or_else(|| invalid(format!("missing loaded dependency {name} ({version})")))?;
        if dependency.manifest.language_version != graph.manifest.language_version
            || dependency.manifest.language_component_registry_digest
                != graph.manifest.language_component_registry_digest
        {
            return Err(invalid("dependency language definition differs"));
        }
        dependencies.push(dependency);
    }
    let mut constants = BTreeSet::new();
    let mut signatures = crate::Rows::new();
    for table in profile.tables() {
        let mut entries: Vec<_> = read_index(path, profile, table)?.into_iter().collect();
        entries.sort_unstable_by_key(|(_, offset)| *offset);
        if entries
            .first()
            .is_some_and(|(_, offset)| *offset != MAGIC.len() as u64)
            || entries
                .windows(2)
                .any(|pair| pair[1].1 - pair[0].1 <= HEADER)
        {
            return Err(invalid(format!("{table}: invalid indexed frame offsets")));
        }
        let mut dump = if entries.is_empty() {
            let (_, size) = open_dump(path, table)?;
            if size != MAGIC.len() as u64 {
                return Err(invalid(format!("{table}: empty index for nonempty dump")));
            }
            None
        } else {
            None
        };
        let mut previous_key = None::<Arc<Object>>;
        for (position, (hash, offset)) in entries.iter().enumerate() {
            let cached = options
                .previous
                .filter(|previous| previous.unified == graph.unified)
                .and_then(|graph| graph.by_content_hash(table, hash))
                .or_else(|| {
                    dependencies
                        .iter()
                        .find_map(|graph| graph.by_content_hash(table, hash))
                });
            // Unified rows are validated under the current manifest even
            // when the decoded object can be reused (A-4, U-VER-4).
            let must_read = graph.unified || table == "constants" || (profile == WireProfile::V16
                && matches!(table, "structures" | "structure_types" | "structure_layouts" | "structure_bindings"));
            let object = if let Some(node) = cached.filter(|_| !must_read) {
                Arc::clone(node.object())
            } else {
                if dump.is_none() {
                    dump = Some(open_dump(path, table)?);
                }
                let (reader, size) = dump.as_mut().unwrap();
                reader.seek(SeekFrom::Start(*offset))?;
                let frame = read_frame(
                    reader, &graph.manifest, profile, *offset, *size, table, None, None, None,
                    |raw| super::decode_unified_row(table, raw, Some(&signatures)),
                )?;
                if graph.unified && table == "function_signatures" {
                    signatures.insert(frame.key.clone(), frame.row.clone());
                }
                let next = entries.get(position + 1).map_or(*size, |entry| entry.1);
                if hex::encode(frame.hash) != *hash || frame.next != next {
                    return Err(invalid(format!(
                        "{table}: index does not match frame at {offset}"
                    )));
                }
                if let Some(node) = cached {
                    Arc::clone(node.object())
                } else {
                    Arc::new(Object {
                        table,
                        content_hash: hash.clone(),
                        storage_key: frame.key,
                        row: Row::parse(profile, table, frame.row)?,
                    })
                }
            };
            // Cache reuse must not bypass the local edition check.
            if let Row::SignatureRow(row) = &object.row {
                super::resolve_function_signature(
                    &graph.manifest, &row.function_signature_hash, &row.function_signature_content,
                )?;
            }
            if let Row::Constant(row) = &object.row {
                if !constants.insert(row.name.clone()) {
                    return Err(invalid(format!("duplicate constant name {}", row.name)));
                }
            }
            if let Row::Function(row) = &object.row {
                if (row.c_import.is_some() && profile != WireProfile::V15)
                    || (row.foreign()?.is_some() && profile != WireProfile::V17)
                {
                    return Err(invalid("cached function import does not match the storage profile"));
                }
            }
            if let Row::StaticVariable(row) = &object.row {
                bind_static_variable(&object.storage_key, options.package_name, row)?;
            }
            if let Row::UnifiedFunction(row) = &object.row {
                super::primitive::check_owner(&row.canonical_body, options.package_name)?;
            }
            if previous_key
                .as_ref()
                .is_some_and(|previous| previous.storage_key >= object.storage_key)
            {
                return Err(invalid(format!(
                    "{table}: duplicate or unordered storage key"
                )));
            }
            previous_key = Some(Arc::clone(&object));
            graph.insert(object)?;
        }
    }

    for dependency in dependencies {
        for node in dependency.objects() {
            graph.insert(Arc::clone(node.object()))?;
        }
    }
    if profile == WireProfile::Unified {
        // The admitted unified IMPORTS table is the sole source of the
        // package's declared slots (plan item 025). The rows were decoded
        // and validated above; register them through the shared admission.
        let mut imports = super::Rows::new();
        for (_, index) in graph.by_table.get("imports").into_iter().flatten() {
            let object = &graph.objects[*index];
            let Row::UnifiedImport(row) = &object.row else {
                return Err(invalid("imports: unexpected unified row shape"));
            };
            imports.insert(object.storage_key.clone(), serde_json::to_value(row)?);
        }
        graph.admit_unified_imports(&imports)?;
    }
    graph.resolve(None, &[])?;
    if graph.unified {
        graph.resolve_publications(UnifiedView::Local(options.package_name))?;
    }
    Ok(graph)
}

/// Only a package's own rows define its publication. A linked view may also
/// contain provider imports and objects. A storage read has no owner name
/// and must defer package-bound identities to named graph admission.
#[derive(Clone, Copy)]
enum UnifiedView<'a> {
    Local(Option<&'a str>),
    Linked(Option<&'a str>),
    Storage,
}

impl Graph {
    fn empty(manifest: Manifest) -> Self {
        Self {
            manifest,
            objects: Vec::new(),
            by_table: BTreeMap::new(),
            primary: BTreeMap::new(),
            outgoing: Vec::new(),
            incoming: Vec::new(),
            calls: Vec::new(),
            call_references: Vec::new(),
            package_references: Vec::new(),
            unified_imports: Vec::new(),
            unified: false,
            c_structure_layouts: BTreeMap::new(),
            exact_structure_layouts: BTreeMap::new(),
            checked_record_layouts: BTreeMap::new(),
            shared_signatures: BTreeMap::new(),
        }
    }

    /// The admitted unified IMPORTS rows, in canonical `(library, type)` key
    /// order. Empty until [`Graph::admit_unified_imports`] registers the
    /// table.
    pub fn unified_imports(&self) -> &[super::unified_imports::Import] {
        &self.unified_imports
    }

    /// Register the admitted unified IMPORTS table (plan item 019). The
    /// projection consumes these rows as its sole source of import
    /// declarations; the complete canonical rows, including the selected
    /// native-package versions, are retained for exact builds while
    /// VersionHash sees the `(library, type)` slots only (ADR-075, U-IMP-3
    /// and U-IMP-6). Admission reuses the unified table checks: canonical
    /// rows, unique keys and the published-version rule. A second admission
    /// is rejected.
    pub fn admit_unified_imports(&mut self, rows: &crate::Rows) -> Result<()> {
        if !self.unified_imports.is_empty() {
            return Err(invalid("the unified IMPORTS table is already admitted"));
        }
        self.unified_imports = crate::unified_imports::from_rows(rows, true)?;
        Ok(())
    }

    /// Register the unified IMPORTS table of an in-memory workspace state
    /// (plan item 101): identical to [`Graph::admit_unified_imports`] except
    /// that a `native_package` row may omit its selected version (U-IMP-3:
    /// only an unresolved workspace package may omit it, and only until
    /// selection). Stored publications keep the published requirement.
    pub fn admit_unified_imports_workspace(&mut self, rows: &crate::Rows) -> Result<()> {
        if !self.unified_imports.is_empty() {
            return Err(invalid("the unified IMPORTS table is already admitted"));
        }
        self.unified_imports = crate::unified_imports::from_rows(rows, false)?;
        Ok(())
    }

    /// Resolve logical rows already in memory. A historical view must
    /// include any dependency rows its pins require. Unified publication
    /// membership is checked on local rows, before merging providers with
    /// [`Graph::from_linked_package`].
    ///
    /// For a unified-profile package the owning package name is unknown at
    /// this entry point, so a static-variables row fails the U-SV-2 binding;
    /// use [`Graph::from_named_package`] to supply it (U-SV-5).
    pub fn from_package(package: &Package) -> Result<Self> {
        Self::from_named_package(package, None)
    }

    /// Resolve logical rows already in memory, with the explicit owning
    /// package name of admission (U-SV-5). The name binds the unified
    /// STATIC_VARIABLES identity (U-SV-2); it is never inferred from a
    /// directory name and it is not a manifest member. For historical
    /// packages the name is unused.
    pub fn from_named_package(package: &Package, package_name: Option<&str>) -> Result<Self> {
        if package.is_unified_profile() {
            return Self::from_unified_package(package, UnifiedView::Local(package_name));
        }
        if !super::valid_table_layout(&package.tables) {
            return Err(invalid("expected the declared SPG tables"));
        }
        let mut graph = Self::empty(package.manifest.clone());
        let profile = WireProfile::for_manifest(&package.manifest);
        for table in TABLES.into_iter().chain(package.tables.contains_key("imports").then_some("imports")) {
            let rows = package
                .tables
                .get(table)
                .ok_or_else(|| invalid(format!("missing SPG table {table}")))?;
            for (key, value) in rows {
                let row = Row::parse(profile, table, value.clone())?;
                if table != "static_variables" && row.primary_key().join(":") != *key {
                    return Err(invalid(format!(
                        "{table}: row key does not match primary key columns"
                    )));
                }
                graph.insert(Arc::new(Object {
                    table,
                    content_hash: content_hash(key, value)?,
                    storage_key: key.clone(),
                    row,
                }))?;
            }
        }
        graph.resolve(None, &[])?;
        Ok(graph)
    }

    /// Resolve a merged dependency view after each publication has passed
    /// local admission. Provider imports are not slots of the local
    /// publication, so the merged view cannot re-derive its VersionHash.
    /// The caller must keep package-scoped static variables local.
    pub fn from_linked_package(package: &Package, package_name: Option<&str>) -> Result<Self> {
        if package.is_unified_profile() {
            Self::from_unified_package(package, UnifiedView::Linked(package_name))
        } else {
            Self::from_named_package(package, package_name)
        }
    }

    /// Check a stamped package before writing or returning its rows.
    /// Entirely unstamped tables are also used as intermediate workspaces
    /// and do not yet express a publication claim.
    pub(super) fn check_stored_publication(
        package: &Package, scope: Option<&crate::hosted_vector::SelectedDispatch>,
    ) -> Result<()> {
        if ["versions", "bindings", "structure_bindings", "exports"]
            .iter().all(|table| package.tables[*table].is_empty())
        {
            return Ok(());
        }
        Self::from_unified_in(package, UnifiedView::Storage, scope, &[])?;
        Ok(())
    }

    /// Resolve the rows of a unified-profile package (plan items 034+).
    ///
    /// Every row passes the shared unified record validation
    /// ([`super::check_semantic_record`]) before its graph node is built:
    /// the strict row parse plus the BodyHash, ImplHash and VersionHash
    /// re-derivations of the save and read paths are the same single
    /// implementation, so the graph path never duplicates an identity
    /// formula (plan item 036). The unified IMPORTS table is admitted
    /// through the shared admission, and a static-variables row binds its
    /// package-bound identity over the explicit owning package name
    /// (U-SV-2, U-SV-5): without the name the row fails closed. Invalid
    /// references resolve through the ordinary pin resolution and fail with
    /// their exact diagnostics.
    fn from_unified_package(package: &Package, view: UnifiedView<'_>) -> Result<Self> {
        Self::from_unified_in(package, view, None, &[])
    }

    /// Private candidate projection under an independently replayed selection.
    /// No cache entry may outlive the selected borrow context.
    pub fn from_selected_dispatch(package: &Package, owner: &str, selected: &crate::hosted_vector::SelectedDispatch) -> Result<Self> {
        selected.check_graph(package, owner)?;
        Self::from_unified_in(package, UnifiedView::Local(Some(owner)), Some(selected), &[])
    }

    /// Validate the local graph before its VersionHash exists. Structure
    /// roots already select the ABI, but cannot yet be stamped graph rows.
    pub fn from_staged_selection(
        package: &Package, owner: &str, roots: &[StructureBindingRoot],
        selected: Option<&crate::hosted_vector::SelectedDispatch>,
    ) -> Result<Self> {
        if !package.is_unified_profile() || !package.linked_structure_bindings.is_empty()
            || ["versions", "bindings", "structure_bindings", "exports"].iter()
                .any(|table| package.tables.get(*table).is_none_or(|rows| !rows.is_empty()))
        {
            return Err(invalid("expected an unstamped local publication graph"));
        }
        if roots.iter().any(|root| root.structure_name.rsplit_once('.').map(|(slot, _)| slot) != Some(owner)) {
            return Err(invalid("staged structure selection requires a local record"));
        }
        if let Some(scope) = selected {
            scope.check_graph(package, owner)?;
        }
        Self::from_unified_in(package, UnifiedView::Local(Some(owner)), selected, roots)
    }

    fn from_unified_in(
        package: &Package, view: UnifiedView<'_>, selected: Option<&crate::hosted_vector::SelectedDispatch>,
        staged: &[StructureBindingRoot],
    ) -> Result<Self> {
        super::check_unified_manifest(&package.manifest)?;
        if !super::unified_table_layout(&package.tables) {
            return Err(invalid("expected the declared unified profile tables"));
        }
        let mut graph = Self::empty(package.manifest.clone());
        graph.unified = true;
        for table in WireProfile::Unified.tables() {
            // Verification history is excluded from membership and may
            // contain references that resolve only after provider linking.
            if matches!(view, UnifiedView::Storage)
                && matches!(table, "verification_obligations" | "verification_runs")
            {
                continue;
            }
            let rows = package.tables.get(table)
                .ok_or_else(|| invalid(format!("missing SPG table {table}")))?;
            for (key, value) in rows {
                let scope = selected.filter(|s| table == "functions" && key == &s.function().impl_hash);
                // Contextual resolution and owner checks must run in every
                // view, including when another graph decoded the same row.
                let check_links = |row: &Row| -> Result<()> {
                    if let Row::UnifiedFunction(function) = row {
                        if let Some(resolved) = scope {
                            // The current grammar binds its parameter names during
                            // selected replay. Resolve the stored prototype and
                            // check its entire spelling without asking the legacy
                            // context-free grammar to parse the new guard syntax.
                            let sig = package.function_signature(&json!({
                                "function_signature_hash": function.function_signature_hash
                            }))?;
                            if function != resolved.function() || crate::function_signature_text(&sig.typed)?
                                != crate::canonical_ast::row_projector::SIGNATURE {
                                return Err(invalid("scoped dispatcher signature mismatch"));
                            }
                        } else if function.named_text.is_some() {
                            package.function_signature(value)?;
                        }
                        if function.canonical_body["body"]["kind"] == crate::canonical_ast::byte_program::KIND {
                            crate::canonical_ast::byte_program::calls(package, &function.canonical_body)?;
                        }
                    }
                    if let (UnifiedView::Local(name), Row::UnifiedFunction(row)) = (view, row) {
                        super::primitive::check_owner(&row.canonical_body, name)?;
                    }
                    if let (UnifiedView::Local(name) | UnifiedView::Linked(name), Row::StaticVariable(row)) = (view, row) {
                        bind_static_variable(key, name, row)?;
                    }
                    Ok(())
                };
                let build = || {
                    // The in-memory view is a workspace state: an unpinned
                    // native_package import row stays admissible until selection
                    // (U-IMP-3); stored packages keep the published rule.
                    super::check_semantic_record_in(WireProfile::Unified, &package.manifest, table, key, value, false, scope)?;
                    // Contract reviews are opaque to dependency resolution but
                    // must still have the same typed columns as stored reviews.
                    if table == "contracts" {
                        super::Record::new_for(WireProfile::Unified, table, key, value)?;
                    }
                    let row = Row::parse(WireProfile::Unified, table, value.clone())?;
                    if table != "static_variables" && row.primary_key().join(":") != *key {
                        return Err(invalid(format!(
                            "{table}: row key does not match primary key columns"
                        )));
                    }
                    check_links(&row)?;
                    Ok(Arc::new(Object {
                        table,
                        content_hash: crate::record::content_hash_in(key, value, scope)?,
                        storage_key: key.clone(),
                        row,
                    }))
                };
                let object = if table == "functions" && scope.is_none() {
                    crate::record_checks::graph_function(&package.manifest, key, value, build, check_links)?
                } else {
                    build()?
                };
                graph.insert(object)?;
            }
        }
        // The in-memory view of a unified candidate is a workspace state, not
        // a stored publication: a native_package row may still be unpinned
        // between declaring the slot and selecting its version (U-IMP-3, plan
        // item 101). The published requirement stays enforced at the shared
        // record check and at the save and load paths
        // (`check_semantic_record` and `check_local_rows`), and the package
        // read path below keeps admitting with `published = true`.
        graph.admit_unified_imports_workspace(&package.tables["imports"])?;
        // Keep provider roots out of the caller's membership. Only a linked
        // view can use those bindings to classify exact foreign signatures.
        graph.resolve(matches!(view, UnifiedView::Linked(_)).then_some(package), staged)?;
        graph.resolve_publications(view)?;
        Ok(graph)
    }

    /// Re-resolve retained paths against the caller's own slots. A valid
    /// isolated pin cannot disambiguate a second slot or another spelling
    /// of the same source path. Exact revisions of one spelling still use
    /// their own prototype hashes, checked by ast_package_pins.
    fn check_package_paths(&self) -> Result<()> {
        use super::unified_imports::{ImportType, qualified_segments, unique_qualified_match};

        let paths: BTreeSet<_> = self.package_references.iter().flatten()
            .map(|call| (call.package_slot.as_str(), call.qualified_interface.as_str())).collect();
        if paths.is_empty() {
            return Ok(());
        }
        let bound: BTreeSet<_> = self.objects_in_tables(&["bindings"]).filter_map(|node| {
            if let Row::Binding(row) = &node.object().row {
                Some(row.interface_hash.as_str())
            } else {
                None
            }
        }).collect();
        let mut names = BTreeMap::<_, BTreeSet<_>>::new();
        let mut local = BTreeSet::new();
        for node in self.objects_in_tables(&["interfaces"]) {
            let Row::UnifiedInterface(row) = &node.object().row else {
                return Err(invalid("expected a unified interface"));
            };
            let name = row.name.as_str();
            names.entry(qualified_segments(name)?).or_default().insert(name);
            if bound.contains(row.interface_hash.as_str()) {
                local.insert(name);
            }
        }
        // IMPORTS was validated on admission. Keep every original spelling
        // under its segmented key, including overlapping package names.
        let mut slots = BTreeMap::<_, Vec<_>>::new();
        for import in &self.unified_imports {
            if import.kind == ImportType::NativePackage {
                slots.entry(qualified_segments(&import.library)?).or_default().push(import.library.as_str());
            }
        }
        for (slot, name) in paths {
            let path = qualified_segments(name)?;
            let matching = names.get(&path)
                .ok_or_else(|| invalid("missing qualified package interface"))?;
            let mut prefixes = (1..path.len())
                .filter_map(|end| slots.get(&path[..end]))
                .flatten().copied().peekable();
            if prefixes.peek().is_none() {
                return Err(invalid("missing native package slot"));
            }
            let candidates = prefixes.flat_map(|prefix| {
                matching.iter().map(move |&spelling| (prefix, spelling))
            });
            if unique_qualified_match(candidates)? != (slot, name) || local.contains(name) {
                return Err(invalid("ambiguous local and imported interface"));
            }
        }
        Ok(())
    }

    /// Build membership links only after resolving semantic references.
    /// A linked graph contains provider rows outside the owner's selection.
    /// Its owners have already passed local closure validation.
    fn resolve_publications(&mut self, view: UnifiedView<'_>) -> Result<()> {
        use super::graph_membership::{validate_and_visit_members, visit_claimed_members};
        use super::selected_manifest::{SelectedManifest, SemanticRoot};

        let linked = matches!(view, UnifiedView::Linked(_));
        if !linked {
            self.check_package_paths()?;
        }
        let Some(versions) = self.by_table.get("versions") else { return Ok(()) };
        if !linked && versions.len() > 1 {
            return Err(invalid("a unified publication must have exactly one version row"));
        }
        for &source in versions.values() {
            let Row::SelectedVersion(row) = &self.objects[source].row else {
                return Err(invalid("versions: unexpected unified row shape"));
            };
            let manifest = SelectedManifest::deserialize(&row.selected_manifest)?;
            if matches!(view, UnifiedView::Storage) {
                // Storage checks discard the graph and need no navigation index.
                super::graph_membership::validate_membership_closure(self, &manifest)?;
                continue;
            }

            let mut targets = Vec::new();
            if linked {
                visit_claimed_members(self, &manifest, |node| targets.push(node.index))?;
            } else {
                validate_and_visit_members(self, &manifest, |node| targets.push(node.index))?;
            }

            // Resolve composite keys using the same primary index as the
            // ordinary pins. Only slots named in this manifest participate.
            let mut select = |table: &str, key: &[&str]| -> Result<()> {
                let target = self.get(table, key).ok_or_else(|| invalid(format!(
                    "missing selected member {table}[{}]", key.join(":"),
                )))?;
                targets.push(target.index);
                Ok(())
            };
            let version = row.version_hash.as_str();
            for binding in &manifest.bindings {
                select("bindings", &[version, &binding.interface_hash, &binding.arch, &binding.os])?;
            }
            for binding in &manifest.structure_bindings {
                let profile = &binding.target_abi_profile;
                select("structure_bindings", &[
                    version, &binding.structure_name, &profile.abi, &profile.version.to_string(),
                ])?;
                select("structure_types", &[&binding.type_hash])?;
            }
            for export in &manifest.exports {
                select("exports", &[version, &export.interface_hash])?;
            }
            for import in &manifest.imports {
                select("imports", &[&import.key()])?;
            }
            for root in &manifest.roots {
                match root {
                    SemanticRoot::StructureType { type_hash } => select("structure_types", &[type_hash])?,
                    SemanticRoot::StructureLayout { layout_hash } => select("structure_layouts", &[layout_hash])?,
                    // Already resolved by their required member collections.
                    SemanticRoot::EntryPoint { .. } | SemanticRoot::Constant { .. }
                    | SemanticRoot::ContractRequest { .. } => {}
                }
            }

            // A type can be selected both explicitly and by a binding.
            targets.sort_unstable();
            targets.dedup();
            for target in targets {
                self.outgoing[source].push(Edge { relation: Relation::SelectedMember, target });
                self.incoming[target].push(Edge { relation: Relation::SelectedMember, target: source });
            }
        }
        Ok(())
    }

    fn insert(&mut self, object: Arc<Object>) -> Result<()> {
        let table = self.by_table.entry(object.table).or_default();
        if table.contains_key(&object.content_hash) {
            return Ok(());
        }
        let key = if object.table == "static_variables" { vec![Cow::Borrowed(object.storage_key.as_str())] } else { object.row.primary_key() };
        if key
            .iter()
            .enumerate()
            .any(|(index, part)| {
                part.is_empty() && !(matches!(object.table, "bindings" | "structure_bindings") && index >= 2)
            })
        {
            return Err(invalid(format!("{}: empty primary key", object.table)));
        }
        let index = self.objects.len();
        let key: Vec<_> = key.into_iter().map(Cow::into_owned).collect();
        let primary_key = (object.table, key);
        if let Some(&existing) = self.primary.get(&primary_key) {
            // A contract may have distinct request and review metadata in each package.
            // The graph takes that metadata from the first occurrence.
            if let (Row::Contract(left), Row::Contract(right)) =
                (&self.objects[existing].row, &object.row)
            {
                if left.contract_kind == right.contract_kind
                    && left.state_signature == right.state_signature
                {
                    return Ok(());
                }
            }
            if let (Row::Function(left), Row::Function(right)) = (&self.objects[existing].row, &object.row) {
                if left.function_signature_hash == right.function_signature_hash
                    && left.provided_contract_hash == right.provided_contract_hash
                    && (&left.arch, &left.os) == (&right.arch, &right.os)
                    && left.is_foreign() && right.is_foreign()
                {
                    let null = Value::Null;
                    let pin = |row: &Function| super::c_abi::foreign_symbol_key(
                        row.canonical_body.as_ref().unwrap_or(&null), row.c_import.as_ref(),
                    );
                    if let Some(left_pin) = pin(left)? {
                        if pin(right)? == Some(left_pin) {
                            if left.c_import.is_some() && right.c_import.is_none() {
                                // Keep the explicit provider reference regardless of dependency order.
                                table.remove(&self.objects[existing].content_hash);
                                table.insert(object.content_hash.clone(), existing);
                                self.objects[existing] = object;
                            }
                            return Ok(());
                        }
                    }
                }
            }
            return Err(invalid(format!(
                "{}: conflicting primary key {:?}",
                object.table, primary_key.1
            )));
        }
        self.primary.insert(primary_key, index);
        table.insert(object.content_hash.clone(), index);
        self.objects.push(object);
        Ok(())
    }

    fn check_staged_effect_rules(&self) -> Result<BTreeSet<String>> {
        let mut restricted_state = BTreeSet::new();
        use super::record::{SCHEDULING_EFFECTS_PROFILE_REQUIRED, SCHEDULING_EFFECTS_RULE};

        let mut limited = BTreeSet::new();
        let mut contracts = BTreeSet::new();
        for index in self.by_table.get("contract_rules").into_iter().flat_map(|rows| rows.values()) {
            let Row::ContractRule(rule) = &self.objects[*index].row else { unreachable!("contract rule table") };
            if rule.kind == "function_case" {
                super::function_case::check_profile(self.unified, &self.manifest)?;
                let contract = self.get("contracts", &[&rule.contract_hash])
                    .ok_or_else(|| invalid("missing function_case contract"))?;
                if !matches!(&contract.object().row, Row::Contract(row) if row.contract_kind == "function") {
                    return Err(invalid("function_case requires a function contract"));
                }
            }
            if rule.allowed_features.is_some() {
                let contract = self.get("contracts", &[&rule.contract_hash])
                    .ok_or_else(|| invalid("missing only_features contract"))?;
                let Row::Contract(row) = &contract.object().row else { unreachable!("contract table") };
                if row.contract_kind != "function" {
                    if !self.unified || !super::state_contract::supports_declarations(&self.manifest.language_version)
                        || !matches!(row.contract_kind.as_str(), "structure" | "domain")
                    {
                        return Err(invalid("only_features requires an admitted contract kind"));
                    }
                    restricted_state.insert(row.contract_hash.clone());
                }
                if !limited.insert(&rule.contract_hash) {
                    return Err(invalid("duplicate only_features clause"));
                }
            }
            if rule.kind != SCHEDULING_EFFECTS_RULE {
                continue;
            }
            let contract = self.get("contracts", &[&rule.contract_hash])
                .ok_or_else(|| invalid(format!("missing scheduling effect contract {}", rule.contract_hash)))?;
            let Row::Contract(contract) = &contract.object().row else { unreachable!("contract table") };
            if contract.contract_kind != "function" {
                return Err(invalid("scheduling effects require a function contract"));
            }
            if !contracts.insert(rule.contract_hash.as_str()) {
                return Err(invalid(format!("multiple scheduling effect rules for {}", rule.contract_hash)));
            }
        }
        if !self.unified && !contracts.is_empty() {
            return Err(invalid(SCHEDULING_EFFECTS_PROFILE_REQUIRED));
        }
        Ok(restricted_state)
    }

    fn retained_signature(&self, pin: &str, missing: &'static str) -> Result<super::FunctionSignature> {
        let Some(Row::SignatureRow(row)) = self.get("function_signatures", &[pin])
            .map(|node| &node.object().row) else {
            return Err(invalid(missing));
        };
        super::resolve_function_signature(&self.manifest, pin, &row.function_signature_content)
    }

    fn resolve(&mut self, linked: Option<&Package>, staged: &[StructureBindingRoot]) -> Result<()> {
        let restricted_state = self.check_staged_effect_rules()?;
        let mut declared: BTreeSet<&str> = self
            .manifest
            .dependencies
            .keys()
            .map(String::as_str)
            .collect();
        // The declared native-package slots of a unified package come from
        // its admitted IMPORTS table (ADR-073); the unified manifest
        // declares no dependencies (R-1). A package call names one of these
        // slots and the slot's import row resolves as a pin target.
        declared.extend(self.unified_imports.iter()
            .filter(|row| row.kind == super::unified_imports::ImportType::NativePackage)
            .map(|row| row.library.as_str()));
        // The unified profile stores the exact structure family for every
        // edition (specification section 4.7): admit its layouts.
        let exact_tables = if self.unified || self.manifest.language_version == super::EXACT_LAYOUTS_LANGUAGE_VERSION {
            let mut tables = self.exact_structure_tables()?;
            self.exact_structure_layouts = if self.unified {
                super::structure_layout::admit_unified_structure_rows(&tables)?
            } else {
                super::structure_layout::admit_exact_structure_rows(&tables)?
            };
            // Use the same name, ABI and physical-field checks as manifest
            // derivation. Only the layout lookup sees these unstamped tuples.
            for root in staged {
                let name = &root.structure_name;
                let profile = &root.target_abi_profile;
                self.check_structure_root(name, profile, &root.type_hash)?;
                let key = profile.binding_key("", name)?;
                let row = json!({"structure_name":name, "target_abi_profile":profile, "type_hash":root.type_hash});
                if tables.get_mut("structure_bindings").unwrap().insert(key, row).is_some() {
                    return Err(invalid("duplicate staged structure binding"));
                }
            }
            tables
        } else {
            super::Tables::new()
        };
        let layout_source = match linked {
            Some(package) => super::abi_contract::LayoutSource::Package(package),
            None => super::abi_contract::LayoutSource::Local(&exact_tables),
        };
        match self.manifest.language_version.as_str() {
            super::CALLABLE_EFFECTS_LANGUAGE_VERSION => {
                super::state_contract::validate_graph(self, self.unified)?;
                self.c_structure_layouts = super::structure::resolve_graph(self)?;
            }
            super::EXACT_LAYOUTS_LANGUAGE_VERSION => {
                super::state_contract::validate_graph(self, self.unified)?;
            }
            _ => {}
        }
        if self.unified { self.static_constructions()?; }
        self.incoming.resize_with(self.objects.len(), Vec::new);
        let mut bound_names = BTreeMap::new();
        let mut obligation_calls = Vec::new();
        let mut foreign_effects = BTreeMap::new();
        let mut foreign_abis = BTreeMap::new();
        for object in &self.objects {
            if let Row::ContractRule(row) = &object.row {
                if row.kind == super::FOREIGN_EFFECT_RULE {
                    super::c_abi::read_effect(
                        foreign_effects.entry(row.contract_hash.as_str()).or_default(),
                        row.predicate.as_ref().ok_or_else(|| invalid("missing foreign effect"))?,
                    )?;
                } else if row.kind == super::FOREIGN_ABI_RULE {
                    super::c_abi::read_call_abi(
                        foreign_abis.entry(row.contract_hash.as_str()).or_default(),
                        row.predicate.as_ref().ok_or_else(|| invalid("missing foreign ABI"))?,
                    )?;
                }
            }
        }
        let mut static_names = BTreeSet::new();
        let mut deferred_extents = Vec::new();
        for (source, object) in self.objects.iter().enumerate() {
            if let Row::StaticVariable(row) = &object.row {
                if !static_names.insert(&row.name) {
                    return Err(invalid(format!("duplicate static variable name {}", row.name)));
                }
            }
            if let Row::Constant(row) = &object.row {
                super::check_semantic_record(
                    WireProfile::for_manifest(&self.manifest),
                    &self.manifest, "constants", &row.constant_hash,
                    &serde_json::json!({"name": row.name, "canonical_declaration": row.canonical_declaration}),
                    true,
                )?;
            }
            if let Row::Export(export) = &object.row {
                super::CExport::from_value(&self.manifest, &export.declaration)?;
            }
            if let Row::Function(function) = &object.row {
                if !super::valid_binding_target(&function.arch, &function.os) {
                    return Err(invalid("functions: unregistered architecture or OS target"));
                }
            }
            if let Row::Binding(binding) = &object.row {
                if let Some(implementation) = self.get("functions", &[&binding.impl_hash]) {
                    implementation.check_binding_scope((&binding.arch, &binding.os))?;
                }
                if let Some(interface) = self.get("interfaces", &[&binding.interface_hash]) {
                    let name = match &interface.object().row {
                        Row::Interface(row) => &row.name,
                        Row::UnifiedInterface(row) => {
                            if let Some(Row::UnifiedFunction(function)) = self.get("functions", &[&binding.impl_hash])
                                .map(|node| &node.object().row)
                            {
                                self.check_bound_implementation(
                                    row, function, (&binding.arch, &binding.os), |name, profile| {
                                        let node = self.structure_binding(&binding.version_hash, name, profile)?;
                                        let Row::ExactStructureBinding(row) = &node.object().row else { return None };
                                        Some(row.type_hash.as_str())
                                    },
                                )?;
                            }
                            &row.name
                        }
                        _ => unreachable!("interface table"),
                    };
                    let key = (binding.version_hash.clone(), name.clone());
                    let revision = bound_names.entry(key).or_insert(&binding.interface_hash);
                    if *revision != &binding.interface_hash {
                        return Err(invalid(format!(
                            "multiple revisions of {name} in version {}", binding.version_hash
                        )));
                    }
                }
            }
            let import = match &object.row {
                Row::Import(row) => {
                    super::c_abi::check_import_row(&self.manifest, &row.import_hash, &row.provider)?;
                    None
                }
                Row::Function(function) => {
                    let scope = (&*function.arch, &*function.os);
                    let effect = foreign_effects.get(function.provided_contract_hash.as_str()).copied().flatten();
                    let call_abi = foreign_abis.get(function.provided_contract_hash.as_str()).cloned().flatten();
                    if let Some(body) = function.foreign()? {
                        if function.c_import.is_some() {
                            return Err(invalid("imported function also declares an inline import"));
                        }
                        let Some(Row::Import(row)) = self.get("imports", &[&body.import_hash]).map(|node| &node.object().row) else {
                            return Err(invalid(format!("missing C import {}", body.import_hash)));
                        };
                        let provider = super::c_abi::check_import_row(&self.manifest, &row.import_hash, &row.provider)?;
                        Some(super::CImport::resolve(&self.manifest, provider, body.symbol, effect, call_abi, scope)?)
                    } else if let Some(value) = &function.c_import {
                        if call_abi.is_some() {
                            return Err(invalid("foreign ABI rules require an imports table reference"));
                        }
                        Some(super::CImport::from_value(&self.manifest, value, scope)?)
                    } else {
                        if effect.is_some() || call_abi.is_some() {
                            return Err(invalid("foreign rules require an imported implementation"));
                        }
                        None
                    }
                }
            Row::UnifiedFunction(function) => {
                // Replaying a typed expression alone does not establish that
                // its argument and result types match the pinned prototype.
                for entry in function.named_text.iter().flat_map(|text| &text.scalar_references) {
                    let super::named_function_text::ScalarReference::FloatPackage { reference, signature } = entry
                        else { continue };
                    let actual = self.retained_signature(
                        &reference.function_signature_hash, "missing floating package signature",
                    )?;
                    if super::named_function_text::floating::signature(&actual).as_ref() != Some(signature) {
                        return Err(invalid("floating package call disagrees with the retained signature"));
                    }
                }
                // The unified foreign envelope consumes the recorded foreign
                // contract rules of its provided contract with the historical
                // admission semantics (U-FN-10, owner decision of 2026-12-15):
                // the ownership effect and the explicit call ABI are macOS
                // aarch64 surfaces keyed on the exact binding; the recorded
                // call ABI attributes classify with the 051-052 model over
                // the exact signature; and the slot policy that determines
                // the linkage of every buildable resolution admits the rules
                // through the historical `CImport::resolve` validation — a
                // static-only slot always stages its archive and a
                // shared-only slot resolves its macOS linkage as the system
                // SDK whose effect must match the registry. The
                // availability-dependent first-policies validate at the
                // build resolution. A non-foreign unified row refuses
                // recorded foreign rules like the historical profile.
                let effect = foreign_effects.get(function.provided_contract_hash.as_str()).copied().flatten();
                let call_abi = foreign_abis.get(function.provided_contract_hash.as_str()).cloned().flatten();
                // Win64 has a restricted signature even without any foreign
                // rules. Check the exact target and signature in every view.
                let win64 = function.canonical_body["foreign"]["callingConvention"]
                    == super::abi_contract::WIN64_CALLING_CONVENTION;
                let has_rules = effect.is_some() || call_abi.is_some();
                if has_rules || win64 {
                    let declaration =
                        super::unified_imports::ForeignDeclaration::from_body(&function.canonical_body)
                            .map_err(|_| invalid("foreign rules require an imported implementation"))?;
                    let scope = (&*function.arch, &*function.os);
                    if has_rules && scope != ("aarch64", "macos") {
                        if effect.is_some() {
                            return Err(invalid(
                                "C import effects require a macOS aarch64 C provider",
                            ));
                        }
                        return Err(invalid(
                            "explicit C call ABI is available on macOS aarch64",
                        ));
                    }
                    let abi = TargetAbiProfile::for_native_target(scope)?.abi;
                    let slot = declaration.resolve(&self.unified_imports)?;
                    let linkage = match (has_rules, slot.kind) {
                        (true, super::unified_imports::ImportType::StaticLibraryOnly) => {
                            Some(super::CImportLinkage::StaticArchive)
                        }
                        (true, super::unified_imports::ImportType::SharedLibraryOnly) => {
                            Some(super::CImportLinkage::SystemLibrary)
                        }
                        _ => None,
                    };
                    if let Some(linkage) = linkage {
                        let provider = super::c_abi::CImportProvider {
                            abi: abi.clone(),
                            linkage,
                            library: declaration.library.clone(),
                        };
                        super::CImport::resolve(
                            &self.manifest,
                            provider,
                            declaration.symbol.clone(),
                            effect,
                            call_abi.clone(),
                            scope,
                        )?;
                    }
                    let signature = self.retained_signature(
                        &function.function_signature_hash, "missing foreign signature",
                    )?;
                    if win64
                        && (signature.callable_kind() != super::CallableKind::Synchronous
                            || signature.typed.get("type_parameters").is_some())
                    {
                        return Err(invalid(
                            "Win64 imports require a concrete synchronous signature",
                        ));
                    }
                    let parameters: Vec<Value> = signature.typed["parameters"]
                        .as_array()
                        .ok_or_else(|| invalid("missing foreign signature parameters"))?
                        .iter()
                        .map(|parameter| parameter["type"].clone())
                        .collect();
                    let result = &signature.typed["result"];
                    let records = parameters.iter().chain([result])
                        .filter_map(|kind| kind.get("struct_impl_hash")?.as_str());
                    let layouts = super::abi_contract::admitted_foreign_layouts(
                        layout_source, &self.exact_structure_layouts, &abi, records,
                    )?;
                    super::abi_contract::function_abi_contract(
                        &abi,
                        &declaration.calling_convention,
                        &self.manifest.language_version,
                        &parameters,
                        result,
                        &layouts.classified,
                        &call_abi.unwrap_or_default(),
                    )?;
                }
                None
            }
            _ => None,
        };
            let mut outgoing = Vec::new();
            let body_records;
            let region_pins;
            let body_constants;
            if matches!(&object.row, Row::VerificationObligation(r) if r.kind == "function_case") {
                super::function_case::check_profile(self.unified, &self.manifest)?;
            }
            if matches!(&object.row, Row::VerificationObligation(r) if r.kind == "internal_lemma")
                && (!self.unified || self.manifest.language_version != super::CALLABLE_EFFECTS_LANGUAGE_VERSION)
            {
                return Err(invalid("internal lemma requires the unified callable-effects profile"));
            }
            let mut references = object.row.references(&declared)?;
            if self.unified {
                // Proof-only record references need the same exact layout as
                // an executable signature, including nested parameter types.
                match &object.row {
                    Row::ContractRule(rule) if rule.kind != "function_case" => {
                        for ir in [&rule.predicate, &rule.check_boundary].into_iter().flatten() {
                            exact_ir_pins(ir, &declared, &mut references.pins, &mut references.packages)?;
                        }
                    }
                    Row::Contract(contract) => {
                        if let Some(state) = &contract.state_signature {
                            exact_ir_pins(state, &declared, &mut references.pins, &mut references.packages)?;
                        }
                    }
                    _ => {}
                }
            }
            if let Row::Function(function) = &object.row {
                if let Some(source) = function.canonical_body.as_ref().and_then(Value::as_str) {
                    body_constants = super::constant::body_constant_pins(source)?;
                    if !body_constants.is_empty() && !super::constant::supports(&self.manifest.language_version) {
                        return Err(invalid("constant source pins require the SIMD or callable-effects edition"));
                    }
                    for hash in &body_constants {
                        references.pins.insert((Relation::Constant, "constants", Cow::Borrowed(hash)));
                    }
                    if self.manifest.language_version == super::EXACT_LAYOUTS_LANGUAGE_VERSION {
                        body_records = super::structure::body_record_pins(source)?;
                        for hash in &body_records {
                            references.pins.insert((Relation::StructureType, "structure_types", Cow::Borrowed(hash)));
                        }
                        region_pins = super::structure::managed_region_pins(source)?;
                        for (domain, type_hash) in &region_pins {
                            references.pins.insert((Relation::ManagedDomain, "contracts", Cow::Borrowed(domain)));
                            references.pins.insert((Relation::StructureType, "structure_types", Cow::Borrowed(type_hash)));
                        }
                    } else if self.manifest.language_version == super::CALLABLE_EFFECTS_LANGUAGE_VERSION {
                        body_records = super::structure::body_record_pins(source)?;
                        for hash in &body_records {
                            references.pins.insert((Relation::Structure, "structures", Cow::Borrowed(hash)));
                        }
                        region_pins = super::structure::managed_region_pins(source)?;
                        for (domain, record) in &region_pins {
                            references.pins.insert((Relation::ManagedDomain, "contracts", Cow::Borrowed(domain)));
                            references.pins.insert((Relation::Structure, "structures", Cow::Borrowed(record)));
                        }
                    }
                }
            }
            if self.manifest.language_version == super::CALLABLE_EFFECTS_LANGUAGE_VERSION {
                if let Row::StructureType(ty) = &object.row {
                    for member in &ty.ordered_member_types {
                        if let Some(hash) = member.get("type_hash") {
                            references.pins.insert((Relation::StructureType, "structure_types", Cow::Borrowed(pin_str(hash)?)));
                        }
                    }
                }
            }
            let decoded_signature = match &object.row {
                Row::SignatureRow(row) => Some(super::resolve_function_signature(
                    &self.manifest,
                    &row.function_signature_hash,
                    &row.function_signature_content,
                )?),
                _ => None,
            };
            if let Some(signature) = &decoded_signature {
                if self.unified {
                    let names = super::signature_bindings::names(signature)?;
                    if !names.is_empty() {
                        self.shared_signatures.insert(source, names);
                    }
                }
                if self.unified && matches!(
                    signature.buffer_declarations()?, super::signature::BufferDeclarations::NeedsRangeProof
                ) {
                    deferred_extents.push(source);
                }
                // A sum can name an exact record even when its body only forwards an input.
                if self.unified && self.manifest.language_version == super::CALLABLE_EFFECTS_LANGUAGE_VERSION {
                    for kind in signature.typed["parameters"].as_array().into_iter().flatten()
                        .map(|p| &p["type"]).chain([&signature.typed["result"]])
                    {
                        for pin in super::signature_bindings::exact_sum_pins(kind)? {
                            references.pins.insert((Relation::Structure, "structures", Cow::Owned(pin)));
                        }
                    }
                }
                let callback_pins: Vec<_> = signature.typed["parameters"].as_array().into_iter().flatten()
                    .map(|p| &p["type"]).chain([&signature.typed["result"]])
                    .flat_map(crate::callback_records).collect();
                if !callback_pins.is_empty() {
                    if !self.unified || signature.typed["safety"] != "unsafe"
                        || signature.typed.get("callable_kind").is_some()
                        || signature.typed.get("type_parameters").is_some()
                    {
                        return Err(invalid("aggregate callbacks require a unified synchronous unsafe signature"));
                    }
                    let selected = crate::abi_contract::admitted_foreign_layouts(
                        layout_source, &self.exact_structure_layouts, crate::LINUX_X86_64_C_ABI,
                        callback_pins.iter().map(|p| p.0))?;
                    for (pin, hash) in callback_pins {
                        let layout = &selected.exact[pin];
                        if layout.layout_hash() != hash || layout.geometry().size == 0 {
                            return Err(invalid("callback layout does not match selected nonempty record"));
                        }
                        references.pins.insert((Relation::Structure, "structures", Cow::Borrowed(pin)));
                        references.pins.insert((Relation::StructureLayout, "structure_layouts", Cow::Borrowed(hash)));
                    }
                }
                if !self.unified && crate::checked_callback::check_signature(&self.manifest, &signature.typed)?.is_some() {
                    return Err(invalid("checked callable requires a unified graph"));
                }
                if self.unified || self.manifest.language_version == super::EXACT_LAYOUTS_LANGUAGE_VERSION {
                    exact_ir_pins(&signature.typed, &declared, &mut references.pins, &mut references.packages)?;
                }
                for parameter in signature.typed["parameters"].as_array().into_iter().flatten() {
                    if let Some(handle) = super::signature::managed_read_type(&parameter["type"])? {
                        super::state_contract::check_managed_role_mapping(self, &handle)?;
                        references.pins.insert((Relation::ManagedDomain, "contracts", Cow::Borrowed(handle.domain)));
                        references.pins.insert((Relation::Structure, "structures", Cow::Borrowed(handle.record)));
                    }
                }
                if let Some(handle) = super::signature::managed_option_type(&signature.typed["result"])? {
                    super::state_contract::check_managed_role_mapping(self, &handle)?;
                    references.pins.insert((Relation::ManagedDomain, "contracts", Cow::Borrowed(handle.domain)));
                    references.pins.insert((Relation::Structure, "structures", Cow::Borrowed(handle.record)));
                }
                ir_pins(
                    &signature.typed,
                    &declared,
                    &mut references.pins,
                    &mut references.calls,
                )?;
            }
            let scalar_constants = match &object.row {
                Row::UnifiedFunction(function)
                    if references.pins.iter().any(|(relation, _, _)| *relation == Relation::Constant) =>
                    super::constant::scalar_constant_types(&function.canonical_body)?,
                _ => BTreeMap::new(),
            };
            for (relation, table, key) in references.pins {
                let target = self
                    .get(table, &[key.as_ref()])
                    .ok_or_else(|| {
                        invalid(format!(
                            "{}[{}]: missing {relation:?} target {table}[{key}]",
                            object.table, object.storage_key,
                        ))
                    })?
                    .index;
                if let (Relation::Constant, Row::Constant(row)) = (relation, &self.objects[target].row) {
                    if let Some(ty) = scalar_constants.get(key.as_ref()) {
                        if super::constant::scalar_literal_type(&row.canonical_declaration)? != Some(*ty) {
                            return Err(invalid("scalar constant disagrees with its declaration"));
                        }
                    }
                }
                if let (Row::SignatureRow(_), Relation::Constant, Row::Constant(row)) =
                    (&object.row, relation, &self.objects[target].row)
                {
                    if row.canonical_declaration["kind"] != "enum" {
                        return Err(invalid("function signature constant pin must name a nominal enum"));
                    }
                }
                if let (Some(import), Relation::Signature, Row::SignatureRow(row)) =
                    (&import, relation, &self.objects[target].row)
                {
                    import.check_signature(&super::resolve_function_signature(
                        &self.manifest, &row.function_signature_hash, &row.function_signature_content,
                    )?)?;
                }
                if let Row::Contract(contract) = &self.objects[target].row {
                    // A declaration's own rules establish identity only. Until a
                    // boundary-aware closure check exists, refuse any other use,
                    // including unresolved managed handles and structure pins.
                    if restricted_state.contains(&contract.contract_hash)
                        && !matches!(&object.row, Row::ContractRule(rule)
                            if relation == Relation::OwningContract && rule.contract_hash == contract.contract_hash)
                    {
                        return Err(invalid(format!(
                            "missing executable closure for state only_features {}", contract.contract_hash
                        )));
                    }
                    match relation {
                        Relation::ManagedDomain if contract.contract_kind != "domain" => {
                            return Err(invalid("managed region reference requires a domain contract"));
                        }
                        Relation::ProvidedContract | Relation::PublicContract | Relation::RequiredContract
                            if contract.contract_kind != "function" =>
                        {
                            return Err(invalid("function reference requires a function contract"));
                        }
                        _ => {}
                    }
                }
                outgoing.push(Edge { relation, target });
                self.incoming[target].push(Edge {
                    relation,
                    target: source,
                });
            }
            if let Row::VerificationObligation(obligation) = &object.row {
                if obligation.kind == "call_compatibility" {
                    let target = |relation| {
                        outgoing
                            .iter()
                            .find(|edge| edge.relation == relation)
                            .expect("validated call compatibility reference")
                            .target
                    };
                    obligation_calls.push((
                        target(Relation::Caller),
                        target(Relation::Callee),
                        target(Relation::RequiredContract),
                    ));
                }
            }
            let calls: Vec<(usize, usize)> = references
                .calls
                .into_iter()
                .map(|(callee, contract)| {
                    (
                        self.get("functions", &[callee])
                            .expect("resolved call target")
                            .index,
                        self.get("contracts", &[contract])
                            .expect("resolved call contract")
                            .index,
                    )
                })
                .collect();
            // The semantic call references are exactly the body call pins;
            // the obligation edges appended below never join this list.
            self.package_references.push(references.packages);
            self.call_references.push(calls.clone());
            self.calls.push(calls);
            self.outgoing.push(outgoing);
        }
        // All incoming edges are now known, including nested call and
        // callback signatures. Only interface declarations can defer proof.
        for signature in deferred_extents {
            if self.incoming[signature].iter().any(|edge| {
                !matches!(self.objects[edge.target].row, Row::UnifiedInterface(_))
            }) {
                return Err(invalid(super::signature::EXTENT_PROOF_REQUIRED));
            }
        }
        // A caller may retain the provider's shared prototype. Its own
        // implementation (including an unbound one) must always be concrete.
        for &signature in self.shared_signatures.keys() {
            let pin = &self.objects[signature].storage_key;
            if self.incoming[signature].iter().any(|edge| {
                matches!(&self.objects[edge.target].row, Row::UnifiedFunction(row)
                    if row.function_signature_hash == *pin)
            }) {
                return Err(invalid("an implementation requires concrete structure pins"));
            }
        }
        for (caller, callee, contract) in obligation_calls {
            self.calls[caller].push((callee, contract));
        }
        for calls in &mut self.calls {
            calls.sort_unstable();
            calls.dedup();
        }
        for calls in &mut self.call_references {
            calls.sort_unstable();
            calls.dedup();
        }
        if self.unified {
            crate::function_case::check_obligations(self)?;
            self.checked_record_layouts =
                crate::checked_callback::check_graph(self, layout_source, &self.exact_structure_layouts)?;
            self.check_computations()?;
        }
        Ok(())
    }

    fn exact_structure_tables(&self) -> Result<super::Tables> {
        let mut tables = super::Tables::new();
        for table in ["structures", "structure_layouts", "structure_types", "structure_bindings",
            "versions", "contracts", "constants", "static_variables"] {
            tables.insert(table.into(), super::Rows::new());
        }
        for object in &self.objects {
            let value = match &object.row {
                Row::Function(row) if row.is_foreign() => {
                    return Err(invalid("C imports require an exact-layout foreign admission model"));
                }
                Row::StaticVariable(row) => json!({
                    "struct_impl_hash": row.struct_impl_hash,
                    "canonical_initializer": row.canonical_initializer,
                }),
                Row::ExactStructure(row) => {
                    let mut value = json!({"struct_impl_hash": row.struct_impl_hash, "identity_hash": row.identity_hash,
                        "canonical_declaration": row.canonical_declaration});
                    if let Some(contract) = &row.contract_hash {
                        let declaration = serde_json::from_value(row.canonical_declaration.clone())?;
                        super::state_contract::check_structure_attachment(self, contract, &declaration)?;
                        value["contract_hash"] = json!(contract);
                    }
                    value
                }
                Row::ExactStructureLayout(row) => json!({"layout_hash": row.layout_hash,
                    "struct_impl_hash": row.struct_impl_hash, "target_abi_profile": row.target_abi_profile,
                    "layout_descriptor": row.layout_descriptor}),
                Row::ExactStructureType(row) => json!({"type_hash": row.type_hash, "layout_hash": row.layout_hash}),
                Row::ExactStructureBinding(row) => json!({"version_hash": row.version_hash,
                    "structure_name": row.structure_name, "target_abi_profile": row.target_abi_profile,
                    "type_hash": row.type_hash}),
                // The unified profile stores the exact structure family for
                // every edition (section 4.7), so its self-verifying version
                // rows are the version keys the stamped structure bindings
                // resolve against.
                Row::Version(_) | Row::SelectedVersion(_) | Row::Contract(_) => Value::Null,
                Row::Constant(row) => json!({"name": row.name, "canonical_declaration": row.canonical_declaration}),
                _ => continue,
            };
            tables.get_mut(object.table).expect("exact admission table").insert(object.storage_key.clone(), value);
        }
        Ok(tables)
    }
}

type Pin<'a> = (Relation, &'static str, Cow<'a, str>);
type CallPins<'a> = BTreeSet<(&'a str, &'a str)>;

/// Record one typed reference pin borrowed from its row.
fn add<'a>(
    pins: &mut BTreeSet<Pin<'a>>,
    relation: Relation,
    table: &'static str,
    key: &'a str,
) {
    pins.insert((relation, table, Cow::Borrowed(key)));
}

/// Bind the package-bound identity of one unified STATIC_VARIABLES row
/// (U-SV-2): the owning package name is an explicit admission input
/// (U-SV-5), never inferred from a directory name, so admission without it
/// fails closed. The re-derived hash must equal the row's primary key.
fn bind_static_variable(
    key: &str,
    package_name: Option<&str>,
    row: &super::record::StaticVariableRow,
) -> Result<()> {
    let Some(name) = package_name else {
        return Err(invalid(format!(
            "static variable {} requires the owning package name of admission",
            row.name,
        )));
    };
    let derived = super::semantic_identity::static_revision_key(name, &row.name, &row.struct_impl_hash, &row.canonical_initializer)?;
    if derived != key {
        return Err(invalid(format!(
            "static variable {} identity does not bind the owning package {name}",
            row.name,
        )));
    }
    Ok(())
}

struct References<'a> {
    pins: BTreeSet<Pin<'a>>,
    calls: CallPins<'a>,
    packages: BTreeSet<PackageCall>,
}

impl Row {
    fn primary_key(&self) -> Vec<Cow<'_, str>> {
        // The unified IMPORTS row is keyed by the composite
        // `(library, type)` storage key (T-2). The library name may itself
        // contain colons, so pin resolution references the exact joined
        // storage key, which `Import::key` produces.
        if let Self::UnifiedImport(row) = self {
            return vec![Cow::Owned(row.key())];
        }
        let key: Vec<&str> = match self {
            Self::Version(r) => vec![&r.version_hash],
            Self::Interface(r) => vec![&r.interface_hash],
            Self::UnifiedInterface(r) => vec![&r.interface_hash],
            Self::Constant(r) => vec![&r.constant_hash],
            Self::Export(r) => vec![&r.version_hash, &r.interface_hash],
            Self::Function(r) => vec![&r.impl_hash],
            Self::Import(r) => vec![&r.import_hash],
            Self::UnifiedFunction(r) => vec![&r.impl_hash],
            Self::SelectedVersion(r) => vec![&r.version_hash],
            Self::StaticVariable(_) => unreachable!("static key includes explicit owner"),
            Self::SignatureRow(r) => vec![&r.function_signature_hash],
            Self::Contract(r) => vec![&r.contract_hash],
            Self::ContractRule(r) => vec![&r.contract_hash, &r.rule_hash],
            Self::Binding(r) => vec![&r.version_hash, &r.interface_hash, &r.arch, &r.os],
            Self::Structure(r) => vec![&r.struct_impl_hash],
            Self::ExactStructure(r) => vec![&r.struct_impl_hash],
            Self::StructureType(r) => vec![&r.type_hash],
            Self::ExactStructureType(r) => vec![&r.type_hash],
            Self::StructureLayout(r) => vec![&r.layout_hash],
            Self::ExactStructureLayout(r) => vec![&r.layout_hash],
            Self::StructureBinding(r) => {
                match (&r.arch, &r.os) {
                    (Some(arch), Some(os)) => vec![&r.version_hash, &r.name, arch, os],
                    _ => vec![&r.version_hash, &r.name],
                }
            }
            Self::ExactStructureBinding(r) => {
                return vec![Cow::Borrowed(&r.version_hash), Cow::Borrowed(&r.structure_name),
                    Cow::Borrowed(&r.target_abi_profile.abi), Cow::Owned(r.target_abi_profile.version.to_string())];
            }
            Self::VerificationObligation(r) => vec![&r.obligation_hash],
            Self::VerificationRun(r) => vec![&r.run_id],
            // The composite unified import key is handled by the early
            // return above.
            Self::UnifiedImport(_) => unreachable!("handled composite import key"),
        };
        key.into_iter().map(Cow::Borrowed).collect()
    }

    fn references(&self, declared: &BTreeSet<&str>) -> Result<References<'_>> {
        use Relation::*;
        let mut pins: BTreeSet<Pin<'_>> = BTreeSet::new();
        let mut calls = CallPins::new();
        let mut packages = BTreeSet::new();

        match self {
            Self::Version(_) | Self::Constant(_) => {}
            Self::Interface(r) => add(&mut pins, PublicContract, "contracts", &r.public_contract_hash),
            Self::UnifiedInterface(r) => {
                add(&mut pins, PublicContract, "contracts", &r.public_contract_hash);
                add(&mut pins, Signature, "function_signatures", &r.function_signature_hash);
            }
            Self::Export(r) => {
                add(&mut pins, Version, "versions", &r.version_hash);
                add(&mut pins, Interface, "interfaces", &r.interface_hash);
            }
            Self::Import(_) => {}
            Self::UnifiedImport(_) => {
                // The unified import row is scoped to the package and
                // references nothing inside the package (U-IMP-8, section
                // 4.2).
            }
            Self::SelectedVersion(_) => {
                // The unified version row is self-verifying: the VersionHash
                // re-derivation over the carried selected manifest ran at the
                // shared record validation point (U-VER-1 to U-VER-4). The
                // version-stamped tables reach this row through their
                // `version_hash` pins. Once those pins resolve, admission
                // re-projects the manifest in Graph::resolve_publications
                // (U-VER-5..7).
            }
            Self::StaticVariable(r) => {
                let (callee, contract) = super::structure_layout::static_call(&r.canonical_initializer)?;
                add(&mut pins, Implementation, "functions", callee);
                add(&mut pins, RequiredContract, "contracts", contract);
                add(&mut pins, Structure, "structures", &r.struct_impl_hash);
            }
            Self::UnifiedFunction(r) => {
                // A foreign declaration resolves its exact `(library, type)`
                // import row of a native-library type (U-FN-10, section 4.8).
                // The declaration itself was validated by the shared record
                // check through `encode_body`.
                if let Some(declaration) = r.canonical_body.get("foreign") {
                    let library = declaration["library"].as_str()
                        .ok_or_else(|| invalid("foreign declaration carries no library"))?;
                    let kind = declaration["type"].as_str()
                        .ok_or_else(|| invalid("foreign declaration carries no type"))?;
                    let kind = super::unified_imports::ImportType::parse(kind)?;
                    pins.insert((Relation::Import, "imports",
                        Cow::Owned(format!("{library}:{}", kind.as_str()))));
                }
                add(&mut pins, ProvidedContract, "contracts", &r.provided_contract_hash);
                add(&mut pins, Signature, "function_signatures", &r.function_signature_hash);
                // Preserve the full release-shape check previously performed
                // by target traversal before using the exact close pin.
                let _ = super::canonical_ast::file_release::FileRelease::close_requirement(
                    &r.canonical_body,
                )?;
                ast_pins(&r.canonical_body, declared, &mut pins, &mut calls, &mut packages)?;
            }
            Self::Function(r) => {
                if let Some(import) = r.canonical_body.as_ref()
                    .and_then(|body| body["foreign"]["import_hash"].as_str())
                {
                    add(&mut pins, Import, "imports", import);
                }
                add(&mut pins, ProvidedContract, "contracts", &r.provided_contract_hash);
                add(&mut pins, Signature, "function_signatures", &r.function_signature_hash);
                if let Some(body) = &r.canonical_body {
                    ir_pins(body, declared, &mut pins, &mut calls)?;
                }
            }
            Self::SignatureRow(_) => {}
            Self::Contract(r) => match (&*r.contract_kind, &r.state_signature) {
                ("function", None) => {}
                ("structure" | "domain", Some(signature)) => {
                    ir_pins(signature, declared, &mut pins, &mut calls)?;
                }
                _ => return Err(invalid("contract kind and signature do not agree")),
            },
            Self::ContractRule(r) => {
                add(&mut pins, OwningContract, "contracts", &r.contract_hash);
                if r.kind == "syscall_boundary" {
                    let implementation = r.predicate.as_ref()
                        .and_then(|predicate| predicate["syscall_boundary"]["implementation_hash"].as_str())
                        .ok_or_else(|| invalid("missing syscall wrapper implementation"))?;
                    add(&mut pins, Implementation, "functions", implementation);
                }
                // Literal field paths are user data, even when they spell IR pin names.
                if r.kind != "function_case" {
                    for ir in [&r.predicate, &r.check_boundary].into_iter().flatten() {
                        ir_pins(ir, declared, &mut pins, &mut calls)?;
                    }
                }
            }
            Self::Binding(r) => {
                add(&mut pins, Version, "versions", &r.version_hash);
                add(&mut pins, Interface, "interfaces", &r.interface_hash);
                add(&mut pins, Implementation, "functions", &r.impl_hash);
            }
            Self::Structure(r) => {
                add(&mut pins, StructureType, "structure_types", &r.type_hash);
                if let Some(hash) = &r.contract_hash {
                    add(&mut pins, OwningContract, "contracts", hash);
                }
                ir_pins(&r.canonical_declaration, declared, &mut pins, &mut calls)?;
            }
            Self::StructureType(r) => {
                for ir in &r.ordered_member_types {
                    ir_pins(ir, declared, &mut pins, &mut calls)?;
                }
            }
            Self::StructureLayout(r) => add(&mut pins, StructureType, "structure_types", &r.type_hash),
            Self::ExactStructure(r) => {
                if let Some(hash) = &r.contract_hash {
                    add(&mut pins, OwningContract, "contracts", hash);
                }
                ir_pins(&r.canonical_declaration, declared, &mut pins, &mut calls)?;
            }
            Self::ExactStructureLayout(r) => {
                add(&mut pins, Structure, "structures", &r.struct_impl_hash);
                if let Some(fields) = r.layout_descriptor["fields"].as_object() {
                    for field in fields.values() {
                        if let Some(hash) = field.get("layout_hash") {
                            add(&mut pins, StructureLayout, "structure_layouts", pin_str(hash)?);
                        }
                    }
                }
            }
            Self::ExactStructureType(r) => add(&mut pins, StructureLayout, "structure_layouts", &r.layout_hash),
            Self::ExactStructureBinding(r) => {
                add(&mut pins, Version, "versions", &r.version_hash);
                add(&mut pins, StructureType, "structure_types", &r.type_hash);
            }
            Self::StructureBinding(r) => {
                if !matches!((&r.arch, &r.os), (None, None))
                    && !matches!((&r.arch, &r.os), (Some(arch), Some(os)) if
                        (!arch.is_empty() || !os.is_empty()) && super::valid_binding_target(arch, os))
                {
                    return Err(invalid("invalid structure binding target"));
                }
                add(&mut pins, Version, "versions", &r.version_hash);
                add(&mut pins, Structure, "structures", &r.struct_impl_hash);
            }
            Self::VerificationObligation(r) => {
                add(&mut pins, Caller, "functions", &r.caller_impl_hash);
                match (
                    &*r.kind,
                    &r.callee_impl_hash,
                    &r.struct_impl_hash,
                    &r.public_contract_hash,
                    &r.caller_required_contract_hash,
                ) {
                    // History only. The kind participates in identity. Neither a caller
                    // reference nor a lemma attempt establishes body coverage.
                    ("body_conformance" | "internal_lemma" | "function_case", None, None, None, None) => {}
                    ("call_compatibility" | "function_case", Some(callee), None, None, Some(required)) => {
                        add(&mut pins, Callee, "functions", callee);
                        add(&mut pins, RequiredContract, "contracts", required);
                    }
                    ("public_refinement" | "function_case", None, None, Some(public), None) => {
                        add(&mut pins, PublicContract, "contracts", public)
                    }
                    ("structure_contract_check", None, Some(structure), None, None) => {
                        add(&mut pins, Structure, "structures", structure)
                    }
                    _ => {
                        return Err(invalid(
                            "verification obligation kind and references do not agree",
                        ))
                    }
                }
            }
            Self::VerificationRun(r) => {
                add(&mut pins, Obligation, "verification_obligations", &r.obligation_hash)
            }
        }
        Ok(References { pins, calls, packages })
    }
}

/// Domain edges are checked at the signature and managed-read boundaries.
/// Of a validated handle's fields, only the record contains a nested pin.
/// In particular, role names cannot denote IR nodes or additional edges.
fn pin_source(ir: &Value) -> &Value {
    if matches!(super::managed_read_type(ir), Ok(Some(_))) {
        &ir["managed_region"]["record"]
    } else {
        ir
    }
}

fn ir_pins<'a>(
    ir: &'a Value,
    declared: &BTreeSet<&str>,
    pins: &mut BTreeSet<Pin<'a>>,
    calls: &mut CallPins<'a>,
) -> Result<()> {
    let ir = pin_source(ir);
    match ir {
        Value::Object(object) => {
            if crate::checked_callback::requirement(ir)?.is_some() {
                let callable = &ir["callable"];
                add(pins, Relation::Signature, "function_signatures", pin_str(&callable["signature_hash"])?);
                add(pins, Relation::RequiredContract, "contracts", pin_str(&callable["required_contract_hash"])?);
                return Ok(());
            }
            if let Some(reference) = object.get("package_call") {
                // ADR-073 package call reference: exact interface, required
                // contract and signature pins plus a declared native package
                // slot. Missing rows fail through the ordinary pin resolution.
                if object.len() != 2 || !object.contains_key("arguments") {
                    return Err(invalid("unexpected package call fields"));
                }
                let parsed: super::canonical_ast::PackageCall =
                    serde_json::from_value(reference.clone())
                        .map_err(|error| invalid(format!("invalid package call reference: {error}")))?;
                parsed.validate().map_err(|error| invalid(error.to_string()))?;
                if !declared.contains(parsed.package_slot.as_str()) {
                    return Err(invalid(format!(
                        "package call references an undeclared package slot {}",
                        parsed.package_slot
                    )));
                }
                let required_interface = pin_str(reference.get("required_interface_hash")
                    .ok_or_else(|| invalid("missing package call interface pin"))?)?;
                let required_contract = pin_str(reference.get("required_contract_hash")
                    .ok_or_else(|| invalid("missing package call contract pin"))?)?;
                let signature = pin_str(reference.get("function_signature_hash")
                    .ok_or_else(|| invalid("missing package call signature pin"))?)?;
                pins.insert((Relation::Interface, "interfaces", Cow::Borrowed(required_interface)));
                pins.insert((Relation::RequiredContract, "contracts", Cow::Borrowed(required_contract)));
                pins.insert((Relation::Signature, "function_signatures", Cow::Borrowed(signature)));
                if let Some(arguments) = object.get("arguments") {
                    ir_pins(arguments, declared, pins, calls)?;
                }
                return Ok(());
            }
            if let Some(hash) = object.get("struct_impl_hash") {
                pins.insert((Relation::Structure, "structures", Cow::Borrowed(pin_str(hash)?)));
            }
            if let Some(hash) = object.get("constant_hash") {
                pins.insert((Relation::Constant, "constants", Cow::Borrowed(pin_str(hash)?)));
            }
            match (
                object.get("callee_impl_hash"),
                object.get("required_contract_hash"),
            ) {
                (Some(callee), Some(required)) => {
                    let callee = pin_str(callee)?;
                    let required = pin_str(required)?;
                    calls.insert((callee, required));
                    pins.insert((Relation::Callee, "functions", Cow::Borrowed(callee)));
                    pins.insert((Relation::RequiredContract, "contracts", Cow::Borrowed(required)));
                }
                (None, None) => {}
                _ => {
                    return Err(invalid(
                        "canonical call requires both callee and required contract pins",
                    ))
                }
            }
            for child in object.values() {
                ir_pins(child, declared, pins, calls)?;
            }
        }
        Value::Array(items) => {
            for child in items {
                ir_pins(child, declared, pins, calls)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Follow exact types and unified package requirements embedded in typed
/// signatures and proof IR. A set of individually valid hashes is insufficient.
fn exact_ir_pins<'a>(
    ir: &'a Value, declared: &BTreeSet<&str>, pins: &mut BTreeSet<Pin<'a>>,
    packages: &mut BTreeSet<PackageCall>,
) -> Result<()> {
    let ir = pin_source(ir);
    match ir {
        Value::Object(fields) => {
            if let Some(pin) = fields.get("type_hash") {
                pins.insert((Relation::StructureType, "structure_types", Cow::Borrowed(pin_str(pin)?)));
            }
            if let Some(reference) = fields.get("package_call") {
                ast_package_pins(reference, declared, pins, packages)?;
            }
            for child in fields.values() {
                exact_ir_pins(child, declared, pins, packages)?;
            }
        }
        Value::Array(children) => {
            for child in children {
                exact_ir_pins(child, declared, pins, packages)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Resolve the exact public requirement of an ordinary package call or a
/// syscall adapter. The provider implementation is selected outside the AST.
fn ast_package_pins<'a>(
    reference: &'a Value,
    declared: &BTreeSet<&str>,
    pins: &mut BTreeSet<Pin<'a>>,
    packages: &mut BTreeSet<PackageCall>,
) -> Result<()> {
    // The strict typed validation runs over a detached
    // copy; the pins borrow the exact carried spellings.
    let parsed: super::canonical_ast::PackageCall =
        serde_json::from_value(reference.clone())
            .map_err(|error| invalid(format!("invalid package call reference: {error}")))?;
    parsed.validate().map_err(|error| invalid(error.to_string()))?;
    if !declared.contains(parsed.package_slot.as_str()) {
        return Err(invalid(format!(
            "package call references an undeclared package slot {}",
            parsed.package_slot
        )));
    }
    let required_interface = reference["required_interface_hash"].as_str()
        .ok_or_else(|| invalid("missing package call interface pin"))?;
    let required_contract = reference["required_contract_hash"].as_str()
        .ok_or_else(|| invalid("missing package call contract pin"))?;
    let signature = reference["function_signature_hash"].as_str()
        .ok_or_else(|| invalid("missing package call signature pin"))?;
    // The three pins must describe one retained interface.
    // Resolving each independently would admit substitutions.
    if super::semantic_identity::interface_hash(
        &parsed.qualified_interface, required_contract, signature,
    )? != required_interface {
        return Err(invalid("package call pins do not match the required interface prototype"));
    }
    pins.insert((Relation::Interface, "interfaces", Cow::Borrowed(required_interface)));
    pins.insert((Relation::RequiredContract, "contracts", Cow::Borrowed(required_contract)));
    pins.insert((Relation::Signature, "function_signatures", Cow::Borrowed(signature)));
    // The package call resolves the declared slot's
    // IMPORTS row (section 4.8).
    pins.insert((Relation::Import, "imports", Cow::Owned(format!(
        "{}:{}",
        parsed.package_slot,
        super::unified_imports::ImportType::NativePackage.as_str(),
    ))));
    packages.insert(parsed);
    Ok(())
}

fn ast_direct_pins<'a>(
    reference: &'a Value,
    pins: &mut BTreeSet<Pin<'a>>,
    calls: &mut CallPins<'a>,
) -> Result<()> {
    let callee = reference["impl_hash"].as_str()
        .ok_or_else(|| invalid("the call reference carries no implementation"))?;
    let required = reference["required_contract_hash"].as_str()
        .ok_or_else(|| invalid("the call reference carries no required contract"))?;
    if !reference.as_object().is_some_and(|fields| fields.len() == 2) {
        return Err(invalid("unexpected direct call fields"));
    }
    calls.insert((callee, required));
    add(pins, Relation::Callee, "functions", callee);
    add(pins, Relation::RequiredContract, "contracts", required);
    Ok(())
}

/// Launchers and scoped buffers store exact owners as bare declaration pins.
/// A named owner is reached through the package call's signature and the
/// supplier's selected STRUCTURE_BINDINGS row. Never pick a local layout.
/// Uncompacted record objects use the ordinary struct_impl_hash walk below.
fn compact_owner_pin<'a>(value: &'a Value, pins: &mut BTreeSet<Pin<'a>>) -> Result<()> {
    if crate::signature_bindings::structure_name(value).is_none() {
        add(pins, Relation::Structure, "structures", pin_str(value)?);
    }
    Ok(())
}

/// Semantic reference extraction over a canonical AST envelope (plan item
/// 035). The envelope was strictly validated before admission, so the walk
/// trusts the typed node spellings and never inspects source text:
///
/// - local calls pin an implementation and its required contract. The
///   sequence applications store these pairs in their own typed slots;
/// - package calls, including both sites in a signal restorer, carry the
///   exact required interface, contract and signature pins plus their
///   declared native-package slot (ADR-073);
/// - typed `type_hash` fields pin exact record revisions, including nested
///   factory results, record literals and layout query references;
/// - a body-type surface spelled `Record_<type hash>` pins that revision;
/// - record values and constant references keep the shared untagged pin
///   spellings.
///
/// Primitive references re-derive from the toolchain registry at row
/// admission. Inline closures (including from_fn pull bodies) are traversed
/// regardless of use. A bare callback parameter carries neither a local target
/// set nor an external PackageCall requirement and cannot select a callee.
/// Missing callees and slots fail through ordinary pin resolution.
fn ast_pins<'a>(
    ir: &'a Value,
    declared: &BTreeSet<&str>,
    pins: &mut BTreeSet<Pin<'a>>,
    calls: &mut CallPins<'a>,
    packages: &mut BTreeSet<PackageCall>,
) -> Result<()> {
    use crate::named_function_text::{iterator_chain, observation_call, owned_event, vector_call, zip_consumer};

    let ir = pin_source(ir);
    match ir {
        Value::Object(object) => {
            if let Some(kind) = object.get("kind").and_then(Value::as_str) {
                match kind {
                    "direct_call" | "interface_call" | "method_call" | "float_direct_call" | "record_direct" => {
                        let reference = object.get("reference")
                            .ok_or_else(|| invalid(format!("the {kind} node carries no reference")))?;
                        ast_direct_pins(reference, pins, calls)?;
                    }
                    observation_call::KIND | observation_call::ZIP_KIND => {
                        ast_direct_pins(&ir["call"], pins, calls)?;
                    }
                    iterator_chain::KIND | owned_event::KIND | vector_call::KIND | zip_consumer::KIND => {
                        let references = ir["calls"].as_array()
                            .ok_or_else(|| invalid(format!("the {kind} node carries no calls")))?;
                        for reference in references {
                            ast_direct_pins(reference, pins, calls)?;
                        }
                    }
                    // Closed File and bootstrap projections carry selected nominal
                    // rows alongside inline protocol and provider digests. Only the
                    // nominal fields are keys in the local graph.
                    "file_open" => {
                        for name in ["file", "open_options"] {
                            pins.insert((Relation::Structure, "structures", Cow::Borrowed(pin_str(&ir["types"][name])?)));
                        }
                        for name in ["access", "creation", "error"] {
                            pins.insert((Relation::Constant, "constants", Cow::Borrowed(pin_str(&ir["types"][name])?)));
                        }
                    }
                    "ordinary_run_frame" => {
                        for name in ["error", "read_outcome"] {
                            pins.insert((Relation::Constant, "constants", Cow::Borrowed(pin_str(&ir["receive"][name])?)));
                        }
                    }
                    "ordinary_compiler_launcher" => {
                        compact_owner_pin(&ir["receive"]["owner"], pins)?;
                    }
                    "bootstrap_write_all_forward" => {
                        pins.insert((Relation::Structure, "structures", Cow::Borrowed(pin_str(&ir["transfer_error"])?)));
                    }
                    "scoped_file_buffer" => {
                        compact_owner_pin(&ir["file"], pins)?;
                        pins.insert((Relation::Constant, "constants", Cow::Borrowed(pin_str(&ir["error"])?)));
                        let action = &ir["action"];
                        if action["kind"] == "read_to_end" {
                            pins.insert((Relation::Structure, "structures", Cow::Borrowed(pin_str(&action["options"])?)));
                            for hash in [&action["outcome"], &action["access"][0], &action["creation"][0]] {
                                pins.insert((Relation::Constant, "constants", Cow::Borrowed(pin_str(hash)?)));
                            }
                        }
                    }
                    "package_call" => {
                        let reference = object.get("reference")
                            .ok_or_else(|| invalid("the package call node carries no reference"))?;
                        ast_package_pins(reference, declared, pins, packages)?;
                    }
                    "syscall_adapter" => {
                        for (_, reference) in super::canonical_ast::syscall_adapter::call_sites(ir)? {
                            ast_package_pins(reference, declared, pins, packages)?;
                        }
                    }
                    "file_release" => ast_package_pins(&ir["close"], declared, pins, packages)?,
                    crate::named_function_text::managed_read::KIND => {
                        pins.insert((Relation::ManagedDomain, "contracts", Cow::Borrowed(pin_str(&object["handle"]["managed_region"]["domain_contract_hash"])?)));
                    }
                    crate::named_function_text::transaction::KIND | crate::named_function_text::managed::KIND => {
                        pins.insert((Relation::ManagedDomain, "contracts", Cow::Borrowed(pin_str(&object["domain"])?)));
                    }
                    // PC-4..8: the primitive registry is a toolchain input.
                    // Its reference resolves at row admission, and the AST
                    // walk still descends into every operand below.
                    "primitive_call" => {}
                    // Checked after every signature and incoming binding has resolved.
                    "callback_call" => {}
                    _ => {}
                }
            }
            // A typed revision is independent of the enclosing node's kind.
            // In particular a parent factory also carries a direct call.
            if let Some(hash) = object.get("type_hash") {
                add(pins, Relation::StructureType, "structure_types", pin_str(hash)?);
            }
            if let Some(hash) = object.get("struct_impl_hash").or_else(|| object.get("record_impl_hash")) {
                add(pins, Relation::Structure, "structures", pin_str(hash)?);
            }
            if let Some(hash) = object.get("constant_hash") {
                add(pins, Relation::Constant, "constants", pin_str(hash)?);
            }
            for (field, child) in object {
                // Text payloads, identifiers and foreign symbols do not name types.
                if matches!(field.as_str(), "parameters" | "result" | "ty" | "binding" | "element" | "input") {
                    for text in child.as_str().into_iter().chain(child.as_array().into_iter().flatten().filter_map(Value::as_str)) {
                        record_surface_pins(text, pins)?;
                    }
                }
                ast_pins(child, declared, pins, calls, packages)?;
            }
        }
        Value::Array(items) => {
            for child in items {
                ast_pins(child, declared, pins, calls, packages)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Pin the exact record revisions that body-type surfaces spell as
/// `Record_<type hash>` strings (the body-surface record spelling, embedded
/// in compound spellings like `Result<Record_<hash>, I64>`). An occurrence
/// that does not carry the exact digest spelling is left alone: the strict
/// envelope validation already rejected a malformed record surface, and
/// plain identifiers may legitimately contain the prefix.
fn record_surface_pins<'a>(text: &'a str, pins: &mut BTreeSet<Pin<'a>>) -> Result<()> {
    let mut rest = text;
    while let Some(position) = rest.find("Record_") {
        let after = &rest[position + "Record_".len()..];
        rest = after;
        if !after.is_char_boundary(64) || !after[..64].bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)) {
            continue;
        }
        let boundary = after[64..].bytes().next()
            .map(|byte| !(byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
            .unwrap_or(true);
        if boundary {
            pins.insert((Relation::StructureType, "structure_types", Cow::Borrowed(&after[..64])));
        }
    }
    Ok(())
}

fn pin_str(value: &Value) -> Result<&str> {
    value
        .as_str()
        .ok_or_else(|| invalid("canonical IR pin must be a string"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state_contract::Kind;

    #[test]
    fn record_calls_and_parent_factories_pin_types_without_text_scanning() {
        let callee = "01".repeat(32);
        let required = "02".repeat(32);
        let nominal = "03".repeat(32);
        let decoy = format!("Record_{}", "04".repeat(32));
        let reference = serde_json::json!({
            "kind":"record_direct",
            "reference":{"impl_hash":callee, "required_contract_hash":required},
            "signature":{"parameters":[format!("Record_{nominal}")], "result":"bool"}
        });
        let factory = serde_json::json!({"factory":{
            "kind":"interface_call", "reference":reference["reference"], "type_hash":nominal
        }});
        let mut dispatch = serde_json::json!({
            "kind":"checked_stream_dispatch", "direct":[reference],
            "steps":[[0,"Bytes",{"Literal":decoy.as_bytes()}]],
            "symbol":decoy, "text":decoy
        });
        for node in [&dispatch, &factory] {
            let mut pins = BTreeSet::new();
            let mut calls = CallPins::new();
            ast_pins(node, &BTreeSet::new(), &mut pins, &mut calls, &mut BTreeSet::new()).unwrap();
            assert_eq!(calls, BTreeSet::from([(callee.as_str(), required.as_str())]));
            assert_eq!(pins, BTreeSet::from([
                (Relation::Callee, "functions", Cow::Borrowed(callee.as_str())),
                (Relation::RequiredContract, "contracts", Cow::Borrowed(required.as_str())),
                (Relation::StructureType, "structure_types", Cow::Borrowed(nominal.as_str())),
            ]));
        }
        dispatch["direct"][0]["reference"]["required_contract_hash"] = Value::Null;
        assert!(ast_pins(&dispatch, &BTreeSet::new(), &mut BTreeSet::new(), &mut CallPins::new(), &mut BTreeSet::new()).is_err());
    }

    #[test]
    fn syscall_adapter_references_cover_both_prototypes_without_direct_pins() {
        use crate::canonical_ast::{syscall_adapter::{SyscallAdapter, Transfer, Word}, PackageCall};
        use crate::semantic_identity::{interface_hash, SemanticFunction};
        use Relation::{Import, Interface, ProvidedContract, RequiredContract, Signature};

        let call = |name: &str, contract: String, signature: String| PackageCall {
            package_slot: "builtin".into(),
            qualified_interface: name.into(),
            required_interface_hash: interface_hash(name, &contract, &signature).unwrap(),
            required_contract_hash: contract,
            function_signature_hash: signature,
        };
        let signature_for = |text| crate::signature::digest(&crate::canonical_ast::file_acquisition::manifest(), text);
        let syscall = call("builtin.syscall", "11".repeat(32), signature_for(crate::primitive::SYSCALL_I64_SIGNATURE));
        let trap = call("builtin.trap", "33".repeat(32), signature_for("() -> Never"));
        let signature = "55".repeat(32);
        let provided = "66".repeat(32);
        let mut expected = BTreeSet::from([
            (Import, "imports", Cow::Borrowed("builtin:native_package")),
            (ProvidedContract, "contracts", Cow::Borrowed(provided.as_str())),
            (Signature, "function_signatures", Cow::Borrowed(signature.as_str())),
        ]);
        // Inspect the exact references used by Graph::resolve. SPG admission
        // remains closed for this family until its catalog is qualified.
        for (number_operand, transfer, reference) in [
            (39, Transfer::Return, &syscall),
            (15, Transfer::RestoreSignalContext { on_return: trap.clone() }, &trap),
        ] {
            let body = SyscallAdapter {
                call: syscall.clone(), number_operand, words: vec![Word::Zero; 6], transfer,
            }.canonical_body().unwrap();
            let row = Row::UnifiedFunction(SemanticFunction::new(
                &signature, body, &provided, "x86_64", "linux",
            ).unwrap());
            let edges = row.references(&BTreeSet::from(["builtin"])).unwrap();
            add(&mut expected, Interface, "interfaces", &reference.required_interface_hash);
            add(&mut expected, RequiredContract, "contracts", &reference.required_contract_hash);
            add(&mut expected, Signature, "function_signatures", &reference.function_signature_hash);
            assert_eq!(edges.pins, expected);
            assert_eq!(edges.packages, BTreeSet::from([syscall.clone(), (*reference).clone()]));
            assert!(edges.calls.is_empty());
            let error = row.references(&BTreeSet::from(["other"])).err().unwrap();
            assert_eq!(error.to_string(), "package call references an undeclared package slot builtin");
        }
    }

    #[test]
    fn mixed_signature_pins_survive_import_and_publication_selection() {
        use crate::graph_membership::{PublicationSelection, selected_manifest_from_graph};
        let mut package = Package::empty(Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        }).as_unified_profile().unwrap();
        let declaration = serde_json::from_value(json!({
            "name":"example.Pair", "parents":[], "copy_policy":"copyable",
            "fields":[{"name":"x", "type":"I32"}],
        })).unwrap();
        let row = crate::structure_layout::exact_declaration_row(&declaration, |_| unreachable!()).unwrap();
        let pin = row["struct_impl_hash"].as_str().unwrap().to_owned();
        package.tables.get_mut("structures").unwrap().insert(pin.clone(), row);
        let mixed = format!("Option<Result<Record_{pin},I32>>");
        let typed = json!({"parameters":[{"name":"item","type":mixed}], "result":mixed});
        let signature = package.stage_function_signature(&typed).unwrap();
        let contract = "ab".repeat(32);
        package.tables.get_mut("contracts").unwrap().insert(contract.clone(), json!({
            "contract_hash":contract,"contract_kind":"function","user_request_texts":[],"review_records":[],
        }));
        let (text, body) = crate::named_function_text::record_sum::project(
            &typed, "{ return item; }", None,
        ).unwrap();
        let function = crate::semantic_identity::SemanticFunction::from_projection(
            &signature, body, &contract, "x86_64", "linux", Some(text),
        ).unwrap();
        package.tables.get_mut("functions").unwrap().insert(function.impl_hash.clone(), json!(function));
        let graph = Graph::from_package(&package).unwrap();
        let selection = PublicationSelection {
            entry_point: Some(function.impl_hash), ..Default::default()
        };
        let selected = selected_manifest_from_graph(&graph, &selection).unwrap();
        assert_eq!(selected.structures, vec![pin.clone()]);

        package.tables.get_mut("structures").unwrap().remove(&pin);
        let err = Graph::from_package(&package).unwrap_err().to_string();
        assert!(err.contains("missing Structure target structures"), "{err}");
    }

    #[test]
    fn managed_signatures_preserve_exact_role_pins_on_import() {
        let edition = crate::CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let mut package = Package::empty(Manifest {
            language_version: edition.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        });
        let account = package.stage_structure(&serde_json::from_value(json!({
            "name": "ledger.Account", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "amount", "type": "I64"}],
        })).unwrap()).unwrap();
        let peer = package.stage_structure(&serde_json::from_value(json!({
            "name": "ledger.Peer", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "amount", "type": "I64"}],
        })).unwrap()).unwrap();
        assert_ne!(account, peer);
        let ledger = package.stage_structure(&serde_json::from_value(json!({
            "name": "ledger.Ledger", "parents": [], "copy_policy": "copyable",
            "fields": [
                {"name": "left", "type": {"struct_impl_hash": account}},
                {"name": "right", "type": {"struct_impl_hash": account}},
                {"name": "other", "type": {"struct_impl_hash": peer}},
            ],
        })).unwrap()).unwrap();
        // A role named package_call does not introduce an import.
        let domain = package.stage_state_contract(Kind::Domain, &serde_json::from_value(json!({
            "compatibility": "runtime",
            "roles": [
                {"name": "package_call", "shape": {"struct_impl_hash": account}},
                {"name": "destination", "shape": {"struct_impl_hash": account}},
            ],
        })).unwrap(), &[], &[]).unwrap();
        let structure = package.stage_state_contract(Kind::Structure, &serde_json::from_value(json!({
            "roles": [{"name": "self", "shape": {"fields": [{"path": ["amount"], "type": "I64"}]}}],
        })).unwrap(), &[], &[]).unwrap();

        let signature = |contract: &str| json!({
            "parameters": [{"name": "region", "type": {"managed_region": {
                "mode": "shared", "domain_contract_hash": contract,
                "record": {"struct_impl_hash": ledger},
                "role_mapping": {"package_call": "left", "destination": "right"},
            }}}],
            "result": "I64",
        });

        let directory = tempfile::tempdir().unwrap();
        let mut valid = package.clone();
        let valid_signature = valid.stage_function_signature(&signature(&domain)).unwrap();
        let path = directory.path().join("valid");
        crate::save(&path, &valid, Default::default()).unwrap();
        let graph = load_graph(&path, &[edition], Default::default()).unwrap();
        let pins = graph.get("function_signatures", &[&valid_signature]).unwrap();
        assert!(pins.outgoing().any(|(relation, target)| {
            relation == Relation::ManagedDomain && target.object().storage_key == domain
        }));
        assert!(pins.outgoing().any(|(relation, target)| {
            relation == Relation::Structure && target.object().storage_key == ledger
        }));

        let loaded = crate::load(&path, &[edition], Default::default()).unwrap();
        assert_eq!(loaded.tables["function_signatures"], valid.tables["function_signatures"]);
        Graph::from_package(&loaded).unwrap();
        let roundtrip = directory.path().join("roundtrip");
        crate::save(&roundtrip, &loaded, Default::default()).unwrap();
        for file in ["function_signatures.dump", "function_signatures.index.json"] {
            assert_eq!(std::fs::read(path.join(file)).unwrap(), std::fs::read(roundtrip.join(file)).unwrap());
        }

        let mut wrong = signature(&domain);
        wrong["parameters"][0]["type"]["managed_region"]["role_mapping"]["destination"] = json!("other");
        let mut invalid_factory = wrong["parameters"][0]["type"].clone();
        invalid_factory["managed_region"]["mode"] = json!("owned");
        let mut incomplete = signature(&domain);
        incomplete["parameters"][0]["type"]["managed_region"]["role_mapping"] = json!({"package_call":"left"});
        let mut extra = signature(&domain);
        extra["parameters"][0]["type"]["managed_region"]["role_mapping"]["spare"] = json!("other");
        for (label, typed, diagnostic) in [
            ("wrong-contract-kind", signature(&structure), "managed region reference requires a domain contract"),
            ("wrong-record-revision", wrong, "managed role destination requires its exact record revision"),
            ("wrong-factory-revision", json!({"parameters": [], "result": {"option": invalid_factory}}),
             "managed role destination requires its exact record revision"),
            ("unmapped-role", incomplete, "unmapped managed role destination"),
            ("unknown-role", extra, "unknown managed region role"),
        ] {
            let mut invalid = package.clone();
            invalid.stage_function_signature(&typed).unwrap();
            let path = directory.path().join(label);
            crate::save(&path, &invalid, Default::default()).unwrap();
            let error = load_graph(&path, &[edition], Default::default()).unwrap_err();
            assert_eq!(error.to_string(), diagnostic, "{label}");
            let raw = crate::load(&path, &[edition], Default::default()).unwrap();
            assert_eq!(Graph::from_package(&raw).unwrap_err().to_string(), diagnostic, "{label}");
        }
    }
}
