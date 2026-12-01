//! Canonical structure declarations, their identity layers, version-selected
//! catalogs, and the structure tables of the SPG projection.
//!
//! The payload shape and identity rules follow [ADR-054](draft/adr/054-structure-operations-and-object-behavior.md);
//! the identity and layout layering follows [ADR-021](draft/adr/021-structures-and-data-layout.md),
//! the relational projection follows [ADR-028](draft/adr/028-structure-relational-projection.md).
//! Every structure declaration requires the structure language edition.

use super::{
    content_hash, float_kind, invalid, is_simd_constructor, scalar_integer_kind, simd_type,
    Graph, Manifest, Package, Result, Row, STRUCTURE_LANGUAGE_VERSION,
};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The only aggregate kind in this edition.
pub const STRUCT_AGGREGATE_KIND: &str = "struct";

/// Hash domain of the representation-independent structural identity.
const STRUCTURE_IDENTITY_DOMAIN: &str = "llmlang-spg-structure-identity/v1";
/// Hash domain of the type identity (structural identity plus representation requirements).
const STRUCTURE_TYPE_DOMAIN: &str = "llmlang-spg-structure-type/v1";
/// Hash domain of the exact declaration identity (`StructImplHash`).
const STRUCTURE_DECLARATION_DOMAIN: &str = "llmlang-spg-structure-declaration/v1";
/// Hash domain of the target layout identity.
const STRUCTURE_LAYOUT_DOMAIN: &str = "llmlang-spg-structure-layout/v1";

/// Hash domain of the published scalar function-binding identity. Versions
/// without structure selections keep exactly this digest for backward
/// compatibility with earlier packages.
pub(crate) const FUNCTION_BINDINGS_DOMAIN: &str = "llmlang-server-bindings-v3";
/// Hash domain of the version selection digest once structure selections exist.
pub(crate) const SELECTION_BINDINGS_DOMAIN: &str = "llmlang-server-bindings-v4";

/// Whether the language edition defines structure declarations.
pub fn supports_structures(version: &str) -> bool {
    version == STRUCTURE_LANGUAGE_VERSION
}

fn require_structures(manifest: &Manifest) -> Result<()> {
    require_structures_edition(manifest, "structure declarations")
}

/// Require the structure edition for one class-plan surface (`what` names it
/// in the diagnostic).
pub(crate) fn require_structures_edition(manifest: &Manifest, what: &str) -> Result<()> {
    if !supports_structures(&manifest.language_version) {
        return Err(invalid(format!(
            "{what} require language edition {STRUCTURE_LANGUAGE_VERSION}, found {}",
            manifest.language_version
        )));
    }
    Ok(())
}

/// The access policy a declaration grants for its own fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldAccess {
    /// Any code that can name a value of the structure may project its fields.
    Open,
    /// Only the declaring package may construct from, destructure, or project
    /// the fields; other packages hold, move, and borrow values under the
    /// ordinary ownership rules.
    Owner,
}

impl FieldAccess {
    /// Canonical payload spelling of the access policy.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Owner => "owner",
        }
    }

    fn parse(value: &str) -> Result<Self> {
        match value {
            "open" => Ok(Self::Open),
            "owner" => Ok(Self::Owner),
            _ => Err(invalid(format!("invalid structure field_access {value:?}"))),
        }
    }
}

/// The declared copy permission of a structure revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyPolicy {
    /// Copying is derived from the components: an aggregate is copyable when
    /// every field and parent is copyable.
    Structural,
    /// Copying this structure revision is forbidden; the prohibition
    /// propagates to every aggregate that embeds it by value.
    Forbidden,
}

impl CopyPolicy {
    /// Canonical payload spelling of the copy policy.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Structural => "structural",
            Self::Forbidden => "forbidden",
        }
    }

    fn parse(value: &str) -> Result<Self> {
        match value {
            "structural" => Ok(Self::Structural),
            "forbidden" => Ok(Self::Forbidden),
            _ => Err(invalid(format!("invalid structure copy_policy {value:?}"))),
        }
    }
}

/// One own field of a structure declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructureField {
    /// Own field name; unique among the declaration's own fields and distinct
    /// from every parent alias. Must satisfy the identifier rule.
    pub name: String,
    /// Canonical type descriptor: a registered scalar kind name, or an exact
    /// structure reference object produced by canonicalization. Authored
    /// names are rejected.
    pub r#type: Value,
}

/// One ordered parent subobject of a structure declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructureParent {
    /// Unique alias of the parent subobject in the child; distinct from every
    /// own field name and every other parent alias.
    pub name: String,
    /// Exact parent declaration identity (`sha256:`-prefixed).
    pub struct_impl_hash: String,
}

/// The direct member names of one declaration: every parent alias and every
/// own field name (C08).
pub fn direct_member_names(declaration: &StructureDeclaration) -> BTreeSet<String> {
    declaration
        .parents
        .iter()
        .map(|parent| parent.name.clone())
        .chain(declaration.fields.iter().map(|field| field.name.clone()))
        .collect()
}

/// A canonical structure declaration payload. The payload has exactly the
/// fields `name`, `fields`, `parents`, `field_access`, `copy_policy`, and
/// `contract_hash`; lists keep declaration order and are empty when the
/// category has no entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructureDeclaration {
    /// Required qualified identifier (at least one dot). Unique among the
    /// structure names selected in its package version.
    pub name: String,
    /// Required ordered own fields; own names are unique.
    pub fields: Vec<StructureField>,
    /// Required ordered parent subobjects; aliases are unique and do not
    /// collide with own fields. The by-value parent graph is acyclic.
    pub parents: Vec<StructureParent>,
    /// Required access policy for the declaration's own fields.
    pub field_access: FieldAccess,
    /// Required copy permission. Parent prohibitions propagate.
    pub copy_policy: CopyPolicy,
    /// Optional exact reference to a `structure` contract. Its presence and
    /// value agree with the `structures` row column.
    pub contract_hash: Option<String>,
}

/// The three identities derived from a staged declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructureIdentities {
    /// Declaration identity: exact revision reference used by signatures,
    /// bodies, parent pins, and bindings.
    pub struct_impl_hash: String,
    /// Type identity: structural shape plus representation requirements.
    pub type_hash: String,
    /// Structural identity: representation-independent shape.
    pub identity_hash: String,
}

/// Resolved facts about one exact structure revision, used to derive member
/// kinds and copy propagation while staging a declaration that references it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructureSummary {
    /// The exact declaration identity the summary describes.
    pub struct_impl_hash: String,
    /// Representation-independent structural identity of the revision.
    pub identity_hash: String,
    /// Declared copy permission.
    pub copy_policy: CopyPolicy,
    /// The revision's direct member names: every parent alias and every own
    /// field name (C08). The resolver composes them into the recursive
    /// inherited surface through the parent pins, which is what keeps an
    /// own field or alias from redefining an inherited member name.
    pub member_names: BTreeSet<String>,
    /// The exact parent pins of the revision, in declaration order. The
    /// inherited-surface walk follows them; every reference was validated
    /// when the summary was recorded.
    pub parent_pins: Vec<String>,
}

/// Lookup of exact structure revisions across the authoring closure. A
/// declaration may only reference revisions that the resolver can supply; a
/// missing reference is a staging error, which also makes by-value staging
/// cycles impossible: a revision can only reference earlier revisions.
#[derive(Debug, Default)]
pub struct StructureResolver {
    summaries: BTreeMap<String, StructureSummary>,
}

impl StructureResolver {
    /// An empty resolver.
    pub fn new() -> Self {
        Self::default()
    }

    /// Record one resolved revision. Re-recording a hash with a different
    /// summary is an error.
    pub fn insert(&mut self, summary: StructureSummary) -> Result<()> {
        if let Some(existing) = self.summaries.get(&summary.struct_impl_hash) {
            if existing != &summary {
                return Err(invalid(format!(
                    "conflicting structure summary for {}",
                    summary.struct_impl_hash
                )));
            }
            return Ok(());
        }
        self.summaries
            .insert(summary.struct_impl_hash.clone(), summary);
        Ok(())
    }

    /// Record every structure row of a package, with facts derived from its
    /// structure type rows. Callers merge packages in dependency order so the
    /// resolver covers the whole authoring closure.
    pub fn insert_package(&mut self, package: &Package) -> Result<()> {
        for (hash, row) in &package.tables["structures"] {
            let type_hash = row["type_hash"].as_str().ok_or_else(|| {
                invalid(format!("structure {hash}: missing or invalid type_hash"))
            })?;
            let type_row = package.tables["structure_types"].get(type_hash).ok_or_else(
                || invalid(format!("structure {hash}: missing structure type {type_hash}")),
            )?;
            let identity_hash = type_row["identity_hash"].as_str().ok_or_else(|| {
                invalid(format!("structure type {type_hash}: missing or invalid identity_hash"))
            })?;
            let declaration =
                StructureDeclaration::decode(&package.manifest, &row["canonical_declaration"])?;
            self.insert(StructureSummary {
                struct_impl_hash: hash.clone(),
                identity_hash: identity_hash.to_owned(),
                copy_policy: declaration.copy_policy,
                member_names: direct_member_names(&declaration),
                parent_pins: declaration
                    .parents
                    .iter()
                    .map(|parent| parent.struct_impl_hash.clone())
                    .collect(),
            })?;
        }
        Ok(())
    }

    /// Facts for one exact revision, or `None` when the revision is outside
    /// the supplied closure.
    pub fn summary(&self, struct_impl_hash: &str) -> Option<&StructureSummary> {
        self.summaries.get(struct_impl_hash)
    }

    /// The recursive inherited-member surface of one revision (C08): its
    /// direct member names plus every member name reachable through the
    /// parent subobjects, each under any number of alias levels. Composition
    /// fields of the parents contribute only their own name: a nested value's
    /// members stay behind their component path and never enter the
    /// inherited surface. The walk carries a cycle guard; staging and the
    /// graph scan reject by-value cycles, so the guard is defensive.
    pub fn member_surface(&self, struct_impl_hash: &str) -> Result<BTreeSet<String>> {
        let mut surface = BTreeSet::new();
        let mut visiting = BTreeSet::new();
        self.collect_surface(struct_impl_hash, &mut surface, &mut visiting)?;
        Ok(surface)
    }

    fn collect_surface(
        &self,
        struct_impl_hash: &str,
        surface: &mut BTreeSet<String>,
        visiting: &mut BTreeSet<String>,
    ) -> Result<()> {
        if !visiting.insert(struct_impl_hash.to_owned()) {
            return Err(invalid(format!(
                "by-value structure cycle at {struct_impl_hash}"
            )));
        }
        let summary = self.lookup(struct_impl_hash)?;
        surface.extend(summary.member_names.iter().cloned());
        for pin in &summary.parent_pins {
            self.collect_surface(pin, surface, visiting)?;
        }
        visiting.remove(struct_impl_hash);
        Ok(())
    }

    fn lookup<'a>(
        &'a self,
        struct_impl_hash: &str,
    ) -> Result<&'a StructureSummary> {
        self.summary(struct_impl_hash).ok_or_else(|| {
            invalid(format!(
                "structure reference {struct_impl_hash} does not resolve in the authoring closure"
            ))
        })
    }
}

/// Return whether the descriptor is an exact structure reference object and
/// validate its hash spelling. Returns the referenced declaration identity.
pub fn structure_reference_hash(descriptor: &Value) -> Result<Option<&str>> {
    const MISSING: &str = "invalid structure reference";
    let Some(fields) = descriptor.as_object() else {
        return Ok(None);
    };
    if fields.len() != 1 || !fields.contains_key("struct_impl_hash") {
        return Err(invalid(MISSING));
    }
    let hash = fields["struct_impl_hash"]
        .as_str()
        .ok_or_else(|| invalid(MISSING))?;
    validate_structure_hash(hash)?;
    Ok(Some(hash))
}

/// The canonical exact structure reference descriptor for a declaration
/// identity. This object is the chosen hash-reference spelling embedded in
/// canonical type descriptors, signatures, and declaration payloads.
pub fn structure_reference(struct_impl_hash: &str) -> Result<Value> {
    validate_structure_hash(struct_impl_hash)?;
    Ok(json!({"struct_impl_hash": struct_impl_hash}))
}

/// Validate one hash-reference spelling: exactly `sha256:` followed by 64
/// lowercase hexadecimal digits.
pub fn validate_structure_hash(value: &str) -> Result<()> {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return Err(invalid("structure identity must use the sha256: prefix"));
    };
    if hex.len() != 64
        || !hex
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err(invalid("structure identity must be 64 lowercase hex digits"));
    }
    Ok(())
}

/// Validate one identifier: ASCII alphabetic or `_` first, then ASCII
/// alphanumeric or `_`.
pub fn validate_identifier(name: &str) -> Result<()> {
    if !name
        .bytes()
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(invalid(format!("invalid identifier {name:?}")));
    }
    Ok(())
}

/// Validate one qualified identifier: dot-separated identifiers with at least
/// two components, for example `geom.Point`.
pub fn validate_qualified_name(name: &str) -> Result<()> {
    let components: Vec<_> = name.split('.').collect();
    if components.len() < 2 || components.iter().any(|part| validate_identifier(part).is_err()) {
        return Err(invalid(format!(
            "structure name must be a qualified identifier: {name:?}"
        )));
    }
    Ok(())
}

/// Validate one scalar field type name against the owning language edition.
/// Registered kinds are `Bool`, `Unit`, the fixed-width integers, the
/// edition's floating-point kinds, and the SIMD edition's fixed-shape types.
pub fn validate_scalar_field_type(manifest: &Manifest, name: &str) -> Result<()> {
    if matches!(name, "Bool" | "Unit")
        || scalar_integer_kind(name).is_some()
        || float_kind(&manifest.language_version, name).is_some()
        || simd_type(&manifest.language_version, name).is_some()
    {
        return Ok(());
    }
    if name.split(['<', '>', ',']).map(str::trim).any(is_simd_constructor) {
        return Err(invalid(format!(
            "unsupported SIMD field type {name:?} in LLMLang {}",
            manifest.language_version
        )));
    }
    Err(invalid(format!(
        "unknown scalar field type {name:?} in LLMLang {}",
        manifest.language_version
    )))
}

/// Validate and normalize one representation-requirements descriptor. The
/// object has at most the keys `representation` (`default` or `c`),
/// `alignment` (a power-of-two integer of at least 1), and `packed` (a
/// Boolean). `alignment` and `packed` require the `c` representation. The
/// normalized form omits the default representation, so equivalent
/// requirement sets hash identically.
pub fn validate_representation_requirements(value: &Value) -> Result<Value> {
    let fields = value
        .as_object()
        .ok_or_else(|| invalid("representation requirements must be an object"))?;
    let mut representation = "default";
    let mut alignment = None::<u64>;
    let mut packed = None::<bool>;
    for key in fields.keys() {
        match key.as_str() {
            "representation" => {
                representation = fields["representation"]
                    .as_str()
                    .ok_or_else(|| invalid("representation requirement must be default or c"))?;
                if !matches!(representation, "default" | "c") {
                    return Err(invalid(format!(
                        "unsupported representation requirement {representation:?}"
                    )));
                }
            }
            "alignment" => {
                alignment = Some(
                    fields["alignment"]
                        .as_u64()
                        .ok_or_else(|| invalid("alignment requirement must be a nonnegative integer"))?,
                );
            }
            "packed" => {
                packed = Some(
                    fields["packed"]
                        .as_bool()
                        .ok_or_else(|| invalid("packed requirement must be a Boolean"))?,
                );
            }
            _ => return Err(invalid(format!("unknown representation requirement {key:?}"))),
        }
    }
    if (alignment.is_some() || packed.is_some()) && representation != "c" {
        return Err(invalid(
            "alignment and packed requirements require the c representation",
        ));
    }
    if let Some(alignment) = alignment {
        if alignment == 0 || !alignment.is_power_of_two() {
            return Err(invalid("alignment requirement must be a power of two"));
        }
    }
    let mut normalized = Map::new();
    if representation == "c" {
        normalized.insert("representation".into(), json!("c"));
    }
    if let Some(alignment) = alignment {
        normalized.insert("alignment".into(), json!(alignment));
    }
    if let Some(packed) = packed {
        normalized.insert("packed".into(), json!(packed));
    }
    Ok(Value::Object(normalized))
}

/// The normalized member kind contributed by one canonical field type
/// descriptor: the descriptor itself for scalar kinds, or the referenced
/// revision's structural identity for exact structure references.
pub fn member_kind<'a>(
    manifest: &Manifest,
    descriptor: &Value,
    resolved: &impl Fn(&str) -> Result<&'a StructureSummary>,
) -> Result<Value> {
    if let Some(hash) = structure_reference_hash(descriptor)? {
        let summary = resolved(hash)?;
        return Ok(json!(summary.identity_hash));
    }
    let name = descriptor
        .as_str()
        .ok_or_else(|| invalid("field type must be a scalar kind or an exact structure reference"))?;
    validate_scalar_field_type(manifest, name)?;
    Ok(json!(name))
}

/// The representation-independent structural identity of one aggregate shape:
/// the aggregate kind and the ordered member kinds. Field names, declaration
/// names, contracts, and representation requirements do not participate.
pub fn structure_identity_hash(aggregate_kind: &str, member_types: &[Value]) -> Result<String> {
    if member_types.iter().any(|member| !member.is_string()) {
        return Err(invalid("member kinds must be canonical strings"));
    }
    Ok(format!(
        "sha256:{}",
        content_hash(
            STRUCTURE_IDENTITY_DOMAIN,
            &json!({"aggregate_kind": aggregate_kind, "member_types": member_types}),
        )?
    ))
}

/// The type identity: structural identity plus normalized representation
/// requirements. One structural identity can carry several type identities.
pub fn structure_type_hash(
    identity_hash: &str,
    representation_requirements: &Value,
) -> Result<String> {
    validate_structure_hash(identity_hash)?;
    let representation = validate_representation_requirements(representation_requirements)?;
    Ok(format!(
        "sha256:{}",
        content_hash(
            STRUCTURE_TYPE_DOMAIN,
            &json!({
                "identity_hash": identity_hash,
                "representation_requirements": representation,
            }),
        )?
    ))
}

/// The exact declaration identity (`StructImplHash`): the derived type hash,
/// the canonical payload, and the semantic pins the payload carries (parent
/// pins, nested exact field references, and the optional contract pin).
pub fn structure_declaration_hash(
    type_hash: &str,
    declaration: &StructureDeclaration,
) -> Result<String> {
    validate_structure_hash(type_hash)?;
    Ok(format!(
        "sha256:{}",
        content_hash(
            STRUCTURE_DECLARATION_DOMAIN,
            &json!({
                "type_hash": type_hash,
                "declaration": declaration.canonical_value(),
            }),
        )?
    ))
}

/// The target layout identity: type identity, target ABI profile, and the
/// resolved layout descriptor. Layout is derived separately from the
/// declaration; changing the target or the descriptor changes the layout
/// identity without changing the language declaration. The physical
/// descriptor is supplied by the build target's layout derivation.
pub fn structure_layout_hash(
    type_hash: &str,
    target_abi_profile: &Value,
    layout_descriptor: &Value,
) -> Result<String> {
    validate_structure_hash(type_hash)?;
    if !target_abi_profile.is_object() || target_abi_profile.as_object().unwrap().is_empty() {
        return Err(invalid("target ABI profile must be a nonempty object"));
    }
    if !layout_descriptor.is_object() {
        return Err(invalid("layout descriptor must be an object"));
    }
    Ok(format!(
        "sha256:{}",
        content_hash(
            STRUCTURE_LAYOUT_DOMAIN,
            &json!({
                "type_hash": type_hash,
                "target_abi_profile": target_abi_profile,
                "layout_descriptor": layout_descriptor,
            }),
        )?
    ))
}

/// The version selection digest: the version's selected function bindings and
/// structure bindings, each in row-key order. Versions without structure
/// selections keep exactly the published scalar function-binding identity;
/// versions with structure selections hash both tables under the selection
/// domain.
pub fn selection_digest(function_rows: &[&Value], structure_rows: &[&Value]) -> Result<String> {
    if structure_rows.is_empty() {
        return Ok(format!(
            "sha256:{}",
            content_hash(FUNCTION_BINDINGS_DOMAIN, &json!({"bindings": function_rows}))?
        ));
    }
    Ok(format!(
        "sha256:{}",
        content_hash(
            SELECTION_BINDINGS_DOMAIN,
            &json!({"bindings": function_rows, "structures": structure_rows}),
        )?
    ))
}

impl StructureDeclaration {
    /// The canonical payload value stored in the `structures` row. Keys are
    /// emitted in the declared order; `contract_hash` is present exactly when
    /// the declaration attaches a contract.
    pub fn canonical_value(&self) -> Value {
        let mut payload = Map::new();
        payload.insert("name".into(), json!(self.name));
        payload.insert(
            "fields".into(),
            Value::Array(
                self.fields
                    .iter()
                    .map(|field| json!({"name": field.name, "type": field.r#type}))
                    .collect(),
            ),
        );
        payload.insert(
            "parents".into(),
            Value::Array(
                self.parents
                    .iter()
                    .map(|parent| {
                        json!({"name": parent.name, "struct_impl_hash": parent.struct_impl_hash})
                    })
                    .collect(),
            ),
        );
        payload.insert("field_access".into(), json!(self.field_access.as_str()));
        payload.insert("copy_policy".into(), json!(self.copy_policy.as_str()));
        if let Some(contract_hash) = &self.contract_hash {
            payload.insert("contract_hash".into(), json!(contract_hash));
        }
        Value::Object(payload)
    }

    /// Decode and validate one canonical payload value.
    ///
    /// The value must be an object with exactly the payload keys (`contract_hash`
    /// may be absent). The owning manifest supplies the language edition: the
    /// edition must define structures, and every scalar field type must be
    /// registered for it. Exact references and hashes must use the golden
    /// spelling. Authored names are rejected: canonicalize them against the
    /// selected catalog first. Duplicate field names, duplicate or colliding
    /// parent aliases, and invalid identifiers are errors.
    pub fn decode(manifest: &Manifest, value: &Value) -> Result<Self> {
        require_structures(manifest)?;
        let payload = value
            .as_object()
            .ok_or_else(|| invalid("canonical declaration must be an object"))?;
        let required = ["name", "fields", "parents", "field_access", "copy_policy"];
        for key in required {
            if !payload.contains_key(key) {
                return Err(invalid(format!("canonical declaration is missing {key}")));
            }
        }
        for key in payload.keys() {
            if !required.contains(&key.as_str()) && key != "contract_hash" {
                return Err(invalid(format!(
                    "canonical declaration has unknown field {key:?}; \
                     method implementation pins and other non-payload keys are forbidden"
                )));
            }
        }
        let name = payload["name"]
            .as_str()
            .ok_or_else(|| invalid("canonical declaration name must be a string"))?;
        validate_qualified_name(name)?;
        let mut fields = Vec::new();
        let field_entries = payload["fields"]
            .as_array()
            .ok_or_else(|| invalid("canonical declaration fields must be an array"))?;
        let mut names = BTreeSet::new();
        for entry in field_entries {
            let entry = entry
                .as_object()
                .filter(|entry| {
                    entry.len() == 2 && entry.contains_key("name") && entry.contains_key("type")
                })
                .ok_or_else(|| invalid("canonical field must have exactly name and type"))?;
            let name = entry["name"]
                .as_str()
                .ok_or_else(|| invalid("canonical field name must be a string"))?;
            validate_identifier(name)?;
            if !names.insert(name) {
                return Err(invalid(format!("duplicate structure field {name:?}")));
            }
            let descriptor = &entry["type"];
            if structure_reference_hash(descriptor)?.is_none() {
                let name = descriptor.as_str().ok_or_else(|| {
                    invalid("field type must be a scalar kind or an exact structure reference")
                })?;
                validate_scalar_field_type(manifest, name)?;
            }
            fields.push(StructureField {
                name: name.to_owned(),
                r#type: descriptor.clone(),
            });
        }
        let parent_entries = payload["parents"]
            .as_array()
            .ok_or_else(|| invalid("canonical declaration parents must be an array"))?;
        let mut parents = Vec::new();
        let mut aliases = BTreeSet::new();
        for entry in parent_entries {
            let entry = entry
                .as_object()
                .filter(|entry| {
                    entry.len() == 2
                        && entry.contains_key("name")
                        && entry.contains_key("struct_impl_hash")
                })
                .ok_or_else(|| {
                    invalid("canonical parent must have exactly name and struct_impl_hash")
                })?;
            let name = entry["name"]
                .as_str()
                .ok_or_else(|| invalid("canonical parent alias must be a string"))?;
            validate_identifier(name)?;
            if names.contains(name) {
                return Err(invalid(format!(
                    "parent alias {name:?} collides with an own field"
                )));
            }
            if !aliases.insert(name) {
                return Err(invalid(format!("duplicate parent alias {name:?}")));
            }
            let hash = entry["struct_impl_hash"]
                .as_str()
                .ok_or_else(|| invalid("canonical parent pin must be a string"))?;
            validate_structure_hash(hash)?;
            parents.push(StructureParent {
                name: name.to_owned(),
                struct_impl_hash: hash.to_owned(),
            });
        }
        let field_access = FieldAccess::parse(
            payload["field_access"]
                .as_str()
                .ok_or_else(|| invalid("canonical field_access must be a string"))?,
        )?;
        let copy_policy = CopyPolicy::parse(
            payload["copy_policy"]
                .as_str()
                .ok_or_else(|| invalid("canonical copy_policy must be a string"))?,
        )?;
        let contract_hash = match payload.get("contract_hash") {
            Some(value) => {
                let hash = value
                    .as_str()
                    .ok_or_else(|| invalid("canonical contract_hash must be a string"))?;
                validate_structure_hash(hash)?;
                Some(hash.to_owned())
            }
            None => None,
        };
        Ok(Self {
            name: name.to_owned(),
            fields,
            parents,
            field_access,
            copy_policy,
            contract_hash,
        })
    }
}

/// Resolve authored names in one authored declaration payload against the
/// selected catalog and return the canonical declaration. Field types may be
/// registered scalar kinds (kept verbatim), catalog names (replaced by the
/// exact structure reference of their selected revision), or already-canonical
/// exact references (validated and kept). All other inputs are errors.
///
/// The function does not stage any row and does not touch the package.
pub fn canonicalize_declaration(
    manifest: &Manifest,
    catalog: &StructureCatalog,
    authored: &Value,
) -> Result<StructureDeclaration> {
    require_structures(manifest)?;
    let fields = authored
        .get("fields")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("authored declaration fields must be an array"))?;
    let mut resolved_fields = Vec::new();
    for field in fields {
        let entry = field
            .as_object()
            .ok_or_else(|| invalid("authored declaration field must be an object"))?;
        let r#type = entry
            .get("type")
            .ok_or_else(|| invalid("authored declaration field is missing type"))?;
        let mut entry = entry.clone();
        entry.insert(
            "type".into(),
            canonicalize_type_descriptor(manifest, catalog, r#type)?,
        );
        resolved_fields.push(Value::Object(entry));
    }
    let mut canonical = authored.clone();
    canonical["fields"] = Value::Array(resolved_fields);
    StructureDeclaration::decode(manifest, &canonical)
}

/// Resolve authored names in one type descriptor against the selected
/// catalog. Supported descriptor forms are a string (registered scalar kind,
/// kept; catalog name, replaced by its exact structure reference), an exact
/// structure reference object (validated, kept), and an array of descriptors
/// (resolved elementwise). Anything else is an error.
pub fn canonicalize_type_descriptor(
    manifest: &Manifest,
    catalog: &StructureCatalog,
    descriptor: &Value,
) -> Result<Value> {
    require_structures(manifest)?;
    match structure_reference_hash(descriptor) {
        Ok(Some(hash)) => return Ok(json!({"struct_impl_hash": hash})),
        Ok(None) => {}
        Err(_) => {
            if !descriptor.is_array() {
                return Err(invalid(
                    "type descriptor must be a scalar kind, a catalog name, an exact structure reference, or an array",
                ));
            }
        }
    }
    if let Some(name) = descriptor.as_str() {
        if validate_scalar_field_type(manifest, name).is_ok() {
            return Ok(json!(name));
        }
        let hash = catalog.resolve(name).ok_or_else(|| {
            invalid(format!(
                "authored structure name {name:?} is not selected by the catalog"
            ))
        })?;
        return structure_reference(hash);
    }
    if let Some(items) = descriptor.as_array() {
        return Ok(Value::Array(
            items
                .iter()
                .map(|item| canonicalize_type_descriptor(manifest, catalog, item))
                .collect::<Result<_>>()?,
        ));
    }
    Err(invalid(
        "type descriptor must be a scalar kind, a catalog name, an exact structure reference, or an array",
    ))
}

/// A selected structure catalog: the exact declaration selected for each
/// structure name under one package version, plus any imported selections.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StructureCatalog {
    entries: BTreeMap<String, String>,
}

impl StructureCatalog {
    /// An empty catalog.
    pub fn new() -> Self {
        Self::default()
    }

    /// Record one selected name. Binding the same name to a different
    /// declaration in the same catalog is an error.
    pub fn insert(&mut self, name: &str, struct_impl_hash: &str) -> Result<()> {
        validate_qualified_name(name)?;
        validate_structure_hash(struct_impl_hash)?;
        if let Some(existing) = self.entries.get(name) {
            if existing != struct_impl_hash {
                return Err(invalid(format!(
                    "catalog name {name:?} is already selected as {existing}"
                )));
            }
            return Ok(());
        }
        self.entries
            .insert(name.to_owned(), struct_impl_hash.to_owned());
        Ok(())
    }

    /// The exact declaration selected for one name, if any.
    pub fn resolve(&self, name: &str) -> Option<&str> {
        self.entries.get(name).map(String::as_str)
    }

    /// Build the catalog selected by one package version from its
    /// `structure_bindings` rows. The binding name must agree with the
    /// declaration's own name.
    pub fn from_version(package: &Package, version_hash: &str) -> Result<Self> {
        require_structures(&package.manifest)?;
        let mut catalog = Self::new();
        for row in package.tables["structure_bindings"]
            .values()
            .filter(|row| row["version_hash"].as_str() == Some(version_hash))
        {
            let name = row["name"]
                .as_str()
                .ok_or_else(|| invalid("structure binding name must be a string"))?;
            let hash = row["struct_impl_hash"]
                .as_str()
                .ok_or_else(|| invalid("structure binding pin must be a string"))?;
            let declaration = package.tables["structures"]
                .get(hash)
                .ok_or_else(|| {
                    invalid(format!("structure binding selects missing declaration {hash}"))
                })?;
            let declaration = StructureDeclaration::decode(
                &package.manifest,
                &declaration["canonical_declaration"],
            )?;
            if declaration.name != name {
                return Err(invalid(format!(
                    "structure binding name {name:?} does not agree with the declaration {:?}",
                    declaration.name
                )));
            }
            catalog.insert(name, hash)?;
        }
        Ok(catalog)
    }
}

/// Validate one structure contract attachment: the contract kind must be
/// `structure` and its state signature must declare exactly the `self` role
/// described by a named-field view whose canonical field paths cover the
/// declaration's tracked scalar leaves exactly — the own fields through
/// embedded values, and, since C08, every contracted subobject's leaves
/// under its complete parent path. A leaf of a subobject that carries no
/// contract is outside the tracked composition surface and must not appear
/// in the shape. A path may reach through embedded values (`inner.lower`)
/// or parent aliases (`left.base.id`), so an enclosing contract states
/// rules over the fields of a component or an inherited subobject;
/// `lookup` resolves the referenced declarations along those paths and
/// `contracted` reports whether a declaration carries a state contract
/// (keyed by declaration name).
pub(crate) fn validate_structure_contract(
    contract_kind: &str,
    state_signature: Option<&Value>,
    declaration: &StructureDeclaration,
    lookup: &dyn Fn(&str) -> Option<StructureDeclaration>,
    contracted: &dyn Fn(&str) -> bool,
) -> Result<()> {
    if contract_kind != "structure" {
        return Err(invalid(
            "attached contract pin requires a structure contract",
        ));
    }
    let signature = state_signature
        .and_then(Value::as_object)
        .ok_or_else(|| invalid("structure contract requires a state signature"))?;
    let compatibility = signature
        .get("compatibility")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("state signature requires a compatibility mode"))?;
    if !matches!(compatibility, "static" | "runtime" | "disabled") {
        return Err(invalid(format!("unknown compatibility mode {compatibility:?}")));
    }
    let roles = signature
        .get("roles")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("state signature requires ordered roles"))?;
    if roles.len() != 1 {
        return Err(invalid(
            "a structure contract declares exactly the self role",
        ));
    }
    let role = roles[0]
        .as_object()
        .filter(|role| role.len() == 2 && role.contains_key("name") && role.contains_key("shape"))
        .ok_or_else(|| invalid("state role must have exactly name and shape"))?;
    if role["name"].as_str() != Some("self") {
        return Err(invalid(
            "a structure contract state signature names the self role",
        ));
    }
    let shape = role["shape"]
        .as_object()
        .filter(|shape| shape.len() == 1 && shape.contains_key("fields"))
        .ok_or_else(|| {
            invalid(
                "structure contract state signature must describe self by its named fields",
            )
        })?;
    let entries = shape["fields"]
        .as_array()
        .ok_or_else(|| invalid("state shape fields must be an array"))?;
    // The tracked leaf paths of the declaration, in preorder: scalar own
    // fields, and the scalar leaves of every contracted embedded value or
    // parent subobject through its member path. Leaves of untracked
    // subtrees stay outside the shape, exactly like the verifier's tracked
    // surface.
    let mut declared = Vec::new();
    collect_leaf_paths(
        declaration,
        String::new(),
        lookup,
        contracted,
        &mut declared,
        &mut BTreeSet::new(),
    )?;
    if entries.len() != declared.len() {
        return Err(invalid(
            "state signature does not match the declared fields of the structure",
        ));
    }
    let mut shaped = BTreeMap::new();
    for entry in entries {
        let entry = entry
            .as_object()
            .filter(|entry| entry.len() == 2 && entry.contains_key("name") && entry.contains_key("type"))
            .ok_or_else(|| invalid("state shape field must have exactly name and type"))?;
        let name = entry["name"]
            .as_str()
            .ok_or_else(|| invalid("state shape field name must be a string"))?;
        if shaped.insert(name.to_owned(), entry["type"].clone()).is_some() {
            return Err(invalid(format!("duplicate state shape field {name:?}")));
        }
    }
    for (path, kind) in &declared {
        if shaped.get(path) != Some(kind) {
            return Err(invalid(format!(
                "state signature field {path:?} does not match the declaration"
            )));
        }
    }
    Ok(())
}

/// The tracked scalar leaf paths of one declaration through its embedded
/// values and its parent subobjects, with each leaf's declared type. Parent
/// leaves are spelled under the parent alias (the complete path), so a
/// child contract's state signature names every inherited tracked leaf of
/// every subobject next to its own leaves (C08). A level's leaves join the
/// cover only when that declaration carries a contract (`contracted`,
/// keyed by declaration name): untracked leaves are outside the verifier's
/// composition surface. `path` guards against by-value cycles.
fn collect_leaf_paths(
    declaration: &StructureDeclaration,
    prefix: String,
    lookup: &dyn Fn(&str) -> Option<StructureDeclaration>,
    contracted: &dyn Fn(&str) -> bool,
    out: &mut Vec<(String, Value)>,
    path: &mut BTreeSet<String>,
) -> Result<()> {
    if !path.insert(declaration_identity(declaration)) {
        return Err(invalid(format!(
            "structure {} embeds itself by value through {prefix:?}",
            declaration.name
        )));
    }
    let tracked = contracted(&declaration.name);
    for parent in &declaration.parents {
        let leaf = if prefix.is_empty() {
            parent.name.clone()
        } else {
            format!("{prefix}.{}", parent.name)
        };
        let child = lookup(&parent.struct_impl_hash).ok_or_else(|| {
            invalid(format!(
                "state signature path {leaf:?} names structure {}, which is not staged",
                parent.struct_impl_hash
            ))
        })?;
        collect_leaf_paths(&child, leaf, lookup, contracted, out, path)?;
    }
    for field in &declaration.fields {
        let leaf = if prefix.is_empty() {
            field.name.clone()
        } else {
            format!("{prefix}.{}", field.name)
        };
        if let Some(hash) = structure_reference_hash(&field.r#type)
            .map_err(|error| invalid(error.to_string()))?
        {
            let child = lookup(&hash).ok_or_else(|| {
                invalid(format!(
                    "state signature path {leaf:?} names structure {hash}, which is not staged"
                ))
            })?;
            collect_leaf_paths(&child, leaf, lookup, contracted, out, path)?;
            continue;
        }
        if tracked {
            out.push((leaf, field.r#type.clone()));
        }
    }
    path.remove(&declaration_identity(declaration));
    Ok(())
}

/// The key that identifies one declaration on a by-value path: its exact
/// reference when the caller pinned one, otherwise its qualified name.
fn declaration_identity(declaration: &StructureDeclaration) -> String {
    declaration.name.clone()
}

pub(crate) fn stage_row(package: &mut Package, table: &str, key: String, row: Value) -> Result<()> {
    let rows = package.tables.get_mut(table).expect("known table");
    match rows.get(&key) {
        Some(existing) if existing != &row => Err(invalid(format!(
            "{table}: conflicting canonical content for {key}"
        ))),
        Some(_) => Ok(()),
        None => {
            rows.insert(key, row);
            Ok(())
        }
    }
}

impl Package {
    /// Stage one canonical structure declaration: derive the type row and the
    /// exact declaration, and record both rows in the package.
    ///
    /// The owning manifest must define structures. Every exact reference in
    /// the declaration (parent pins and nested field references) must resolve
    /// through `resolved`; supply the local package plus its dependencies in
    /// dependency order. An attached contract must be staged locally and its
    /// state signature must match the declaration. Parent copy prohibitions
    /// must propagate: a declaration with structural copying may not embed a
    /// parent whose copying is forbidden.
    ///
    /// Returns the three identities. Restaging an identical declaration is
    /// idempotent; a hash collision with different canonical content is an
    /// error. Because every reference resolves to an earlier revision, a
    /// by-value staging cycle cannot be constructed.
    pub fn stage_structure(
        &mut self,
        declaration: &StructureDeclaration,
        representation_requirements: &Value,
        resolved: &StructureResolver,
    ) -> Result<StructureIdentities> {
        require_structures(&self.manifest)?;
        let declaration =
            StructureDeclaration::decode(&self.manifest, &declaration.canonical_value())?;
        let representation = validate_representation_requirements(representation_requirements)?;
        let mut member_types = Vec::new();
        let mut inherited = BTreeSet::new();
        for parent in &declaration.parents {
            let summary = resolved.lookup(&parent.struct_impl_hash)?;
            if summary.copy_policy == CopyPolicy::Forbidden
                && declaration.copy_policy == CopyPolicy::Structural
            {
                return Err(invalid(format!(
                    "copy_policy structural conflicts with forbidden parent {:?}",
                    parent.name
                )));
            }
            // C08: an own field or parent alias must not redefine an
            // inherited member name. Every parent's recursive surface joins
            // the inherited set, so each own entry below is checked against
            // the whole parent tree.
            inherited.extend(resolved.member_surface(&parent.struct_impl_hash)?);
            member_types.push(json!(summary.identity_hash));
        }
        for field in &declaration.fields {
            if inherited.contains(&field.name) {
                return Err(invalid(format!(
                    "own field {:?} redefines an inherited field of {:?}; inherited member names are distinct from own fields",
                    field.name, declaration.name
                )));
            }
        }
        for parent in &declaration.parents {
            if inherited.contains(&parent.name) {
                return Err(invalid(format!(
                    "parent alias {:?} redefines an inherited member name of {:?}; choose an alias distinct from every inherited member",
                    parent.name, declaration.name
                )));
            }
        }
        for field in &declaration.fields {
            member_types.push(member_kind(&self.manifest, &field.r#type, &|hash| {
                resolved.lookup(hash)
            })?);
        }
        if let Some(contract_hash) = &declaration.contract_hash {
            let contract = self.tables["contracts"].get(contract_hash).ok_or_else(|| {
                invalid(format!(
                    "attached contract {contract_hash} is not staged in this package"
                ))
            })?;
            let structures = &self.tables["structures"];
            let lookup = |hash: &str| -> Option<StructureDeclaration> {
                structures
                    .get(hash)
                    .and_then(|row| row["canonical_declaration"].as_object())
                    .and_then(|value| {
                        StructureDeclaration::decode(&self.manifest, &Value::Object(value.clone()))
                            .ok()
                    })
            };
            // A subobject joins the tracked surface when its own revision
            // carries a contract in this package (the staging rule keeps
            // attached contracts local); the declaration being staged is
            // tracked by its own attachment.
            let contracted = |name: &str| -> bool {
                name == declaration.name
                    || structures.values().any(|row| {
                        row["canonical_declaration"]["name"] == json!(name)
                            && row
                                .get("contract_hash")
                                .and_then(Value::as_str)
                                .is_some_and(|hash| self.tables["contracts"].contains_key(hash))
                    })
            };
            validate_structure_contract(
                contract["contract_kind"]
                    .as_str()
                    .ok_or_else(|| invalid("contract kind must be a string"))?,
                contract.get("state_signature"),
                &declaration,
                &lookup,
                &contracted,
            )?;
        }
        let identity_hash = structure_identity_hash(STRUCT_AGGREGATE_KIND, &member_types)?;
        let type_hash = structure_type_hash(&identity_hash, &representation)?;
        let struct_impl_hash = structure_declaration_hash(&type_hash, &declaration)?;
        stage_row(
            self,
            "structure_types",
            type_hash.clone(),
            json!({
                "type_hash": type_hash,
                "identity_hash": identity_hash,
                "aggregate_kind": STRUCT_AGGREGATE_KIND,
                "ordered_member_types": member_types,
                "representation_requirements": representation,
            }),
        )?;
        let mut row = Map::new();
        row.insert("struct_impl_hash".into(), json!(struct_impl_hash));
        row.insert("type_hash".into(), json!(type_hash));
        if let Some(contract_hash) = &declaration.contract_hash {
            row.insert("contract_hash".into(), json!(contract_hash));
        }
        row.insert(
            "canonical_declaration".into(),
            declaration.canonical_value(),
        );
        stage_row(self, "structures", struct_impl_hash.clone(), Value::Object(row))?;
        Ok(StructureIdentities {
            struct_impl_hash,
            type_hash,
            identity_hash,
        })
    }

    /// Select one exact declaration for a structure name in a package version.
    ///
    /// The declaration must be staged locally and its own name must agree with
    /// the binding name. Rebinding a name replaces its selection. Returns the
    /// recomputed version selection digest.
    pub fn stage_structure_binding(
        &mut self,
        version_hash: &str,
        name: &str,
        struct_impl_hash: &str,
    ) -> Result<String> {
        require_structures(&self.manifest)?;
        validate_qualified_name(name)?;
        validate_structure_hash(struct_impl_hash)?;
        let row = self.tables["structures"]
            .get(struct_impl_hash)
            .ok_or_else(|| {
                invalid(format!(
                    "structure binding selects missing declaration {struct_impl_hash}"
                ))
            })?
            .clone();
        let declaration =
            StructureDeclaration::decode(&self.manifest, &row["canonical_declaration"])?;
        if declaration.name != name {
            return Err(invalid(format!(
                "structure binding name {name:?} does not agree with the declaration {:?}",
                declaration.name
            )));
        }
        self.tables
            .get_mut("structure_bindings")
            .expect("known table")
            .insert(
                format!("{version_hash}:{name}"),
                json!({
                    "version_hash": version_hash,
                    "name": name,
                    "struct_impl_hash": struct_impl_hash,
                }),
            );
        self.version_selection_digest(version_hash)
    }

    /// Stage one resolved target layout for a structure type. The type row
    /// must be staged locally. Two layouts for the same type and target ABI
    /// profile with differing descriptors are an error. Returns the layout
    /// identity.
    pub fn stage_structure_layout(
        &mut self,
        type_hash: &str,
        target_abi_profile: &Value,
        layout_descriptor: &Value,
    ) -> Result<String> {
        require_structures(&self.manifest)?;
        if !self.tables["structure_types"].contains_key(type_hash) {
            return Err(invalid(format!("missing structure type {type_hash}")));
        }
        let layout_hash = structure_layout_hash(type_hash, target_abi_profile, layout_descriptor)?;
        for existing in self.tables["structure_layouts"].values() {
            if existing["type_hash"] == json!(type_hash)
                && existing["target_abi_profile"] == *target_abi_profile
                && existing["layout_descriptor"] != *layout_descriptor
            {
                return Err(invalid(format!(
                    "conflicting layout descriptor for type {type_hash} and the same target profile"
                )));
            }
        }
        stage_row(
            self,
            "structure_layouts",
            layout_hash.clone(),
            json!({
                "layout_hash": layout_hash,
                "type_hash": type_hash,
                "target_abi_profile": target_abi_profile,
                "layout_descriptor": layout_descriptor,
            }),
        )?;
        Ok(layout_hash)
    }

    /// The version selection digest over this package's selected function
    /// bindings and structure bindings.
    pub fn version_selection_digest(&self, version_hash: &str) -> Result<String> {
        let function_rows: Vec<&Value> = self.tables["bindings"]
            .values()
            .filter(|row| row["version_hash"].as_str() == Some(version_hash))
            .collect();
        let structure_rows: Vec<&Value> = self.tables["structure_bindings"]
            .values()
            .filter(|row| row["version_hash"].as_str() == Some(version_hash))
            .collect();
        selection_digest(&function_rows, &structure_rows)
    }
}

/// Validate every structure row of a loaded graph: declaration and identity
/// recomputation, type-row agreement, contract attachments, binding name
/// agreement, copy propagation, layout uniqueness, version selection digests,
/// and a defensive by-value cycle scan. Called by the graph resolver after
/// reference resolution.
pub(crate) fn validate_graph(graph: &Graph) -> Result<()> {
    let manifest = &graph.manifest;
    let mut declarations = BTreeMap::new();
    let mut summaries = StructureResolver::new();
    for node in graph.objects() {
        match &node.object().row {
            Row::StructureType(row) => {
                require_structures(manifest)?;
                if row.aggregate_kind != STRUCT_AGGREGATE_KIND {
                    return Err(invalid(format!(
                        "unsupported aggregate kind {:?}",
                        row.aggregate_kind
                    )));
                }
                for member in &row.ordered_member_types {
                    validate_member_kind(manifest, member)?;
                }
                let identity = structure_identity_hash(&row.aggregate_kind, &row.ordered_member_types)?;
                if identity != row.identity_hash {
                    return Err(invalid("structure type row does not match its identity"));
                }
                let type_hash = structure_type_hash(&identity, &row.representation_requirements)?;
                if type_hash != row.type_hash {
                    return Err(invalid("structure type row does not match its type identity"));
                }
            }
            Row::Structure(row) => {
                require_structures(manifest)?;
                let declaration = StructureDeclaration::decode(manifest, &row.canonical_declaration)?;
                match (&row.contract_hash, &declaration.contract_hash) {
                    (None, None) => {}
                    (Some(column), Some(payload)) if column == payload => {}
                    _ => {
                        return Err(invalid(
                            "structure contract_hash column must agree with the canonical declaration",
                        ))
                    }
                }
                let recomputed = structure_declaration_hash(&row.type_hash, &declaration)?;
                if recomputed != row.struct_impl_hash {
                    return Err(invalid(format!(
                        "structure {} does not match its declaration identity",
                        row.struct_impl_hash
                    )));
                }
                let type_row = graph
                    .get("structure_types", &[&row.type_hash])
                    .ok_or_else(|| invalid(format!("missing structure type {}", row.type_hash)))?;
                let Row::StructureType(type_values) = &type_row.object().row else {
                    return Err(invalid("structure type pin requires a structure type row"));
                };
                summaries.insert(StructureSummary {
                    struct_impl_hash: row.struct_impl_hash.clone(),
                    identity_hash: type_values.identity_hash.clone(),
                    copy_policy: declaration.copy_policy,
                    member_names: direct_member_names(&declaration),
                    parent_pins: declaration
                        .parents
                        .iter()
                        .map(|parent| parent.struct_impl_hash.clone())
                        .collect(),
                })?;
                declarations.insert(row.struct_impl_hash.clone(), declaration);
            }
            Row::StructureLayout(row) => {
                require_structures(manifest)?;
                let resolved = structure_layout_hash(
                    &row.type_hash,
                    &row.target_abi_profile,
                    &row.layout_descriptor,
                )?;
                if resolved != row.layout_hash {
                    return Err(invalid("layout row does not match its layout identity"));
                }
                if graph.get("structure_types", &[&row.type_hash]).is_none() {
                    return Err(invalid(format!("missing structure type {}", row.type_hash)));
                }
            }
            _ => {}
        }
    }

    // Member agreement, parent copy propagation, and contract attachments.
    for (hash, declaration) in &declarations {
        let row = graph
            .get("structures", &[hash])
            .ok_or_else(|| invalid(format!("missing structure {hash}")))?;
        let Row::Structure(values) = &row.object().row else {
            return Err(invalid("structure pin requires a structure row"));
        };
        let type_row = graph
            .get("structure_types", &[&values.type_hash])
            .ok_or_else(|| invalid(format!("missing structure type {}", values.type_hash)))?;
        let Row::StructureType(type_values) = &type_row.object().row else {
            return Err(invalid("structure type pin requires a structure type row"));
        };
        let mut expected = Vec::new();
        let mut inherited = BTreeSet::new();
        for parent in &declaration.parents {
            let summary = summaries.lookup(&parent.struct_impl_hash)?;
            if summary.copy_policy == CopyPolicy::Forbidden
                && declaration.copy_policy == CopyPolicy::Structural
            {
                return Err(invalid(format!(
                    "structure {hash}: copy_policy structural conflicts with forbidden parent {:?}",
                    parent.name
                )));
            }
            inherited.extend(summaries.member_surface(&parent.struct_impl_hash)?);
            expected.push(json!(summary.identity_hash));
        }
        for field in &declaration.fields {
            if inherited.contains(&field.name) {
                return Err(invalid(format!(
                    "structure {hash}: own field {:?} redefines an inherited field",
                    field.name
                )));
            }
        }
        for parent in &declaration.parents {
            if inherited.contains(&parent.name) {
                return Err(invalid(format!(
                    "structure {hash}: parent alias {:?} redefines an inherited member name",
                    parent.name
                )));
            }
        }
        for field in &declaration.fields {
            expected.push(member_kind(manifest, &field.r#type, &|target| {
                summaries.lookup(target)
            })?);
        }
        if expected != type_values.ordered_member_types {
            return Err(invalid(format!(
                "structure {hash}: canonical declaration members disagree with the type row"
            )));
        }
        if let Some(contract_hash) = &declaration.contract_hash {
            let contract = graph
                .get("contracts", &[contract_hash])
                .ok_or_else(|| invalid(format!("missing attached contract {contract_hash}")))?;
            let Row::Contract(contract) = &contract.object().row else {
                return Err(invalid("contract pin requires a contract row"));
            };
            let lookup = |target: &str| -> Option<StructureDeclaration> {
                let node = graph.get("structures", &[target])?;
                let Row::Structure(values) = &node.object().row else {
                    return None;
                };
                StructureDeclaration::decode(manifest, &values.canonical_declaration).ok()
            };
            // A subobject joins the tracked surface when its own revision
            // carries an attached contract in the graph; the declaration
            // carrying this attachment is tracked by definition.
            let contracted = |name: &str| -> bool {
                name == declaration.name
                    || graph.objects().any(|node| {
                        if let Row::Structure(values) = &node.object().row {
                            if values.canonical_declaration["name"] == json!(name) {
                                return values.contract_hash.is_some();
                            }
                        }
                        false
                    })
            };
            validate_structure_contract(
                &contract.contract_kind,
                contract.state_signature.as_ref(),
                declaration,
                &lookup,
                &contracted,
            )?;
        }
    }

    // Version selections must name their declarations: a binding whose name
    // disagrees with the selected declaration's own name would break catalog
    // resolution while keeping a consistent digest.
    for node in graph.objects() {
        if let Row::StructureBinding(binding) = &node.object().row {
            let row = graph
                .get("structures", &[&binding.struct_impl_hash])
                .ok_or_else(|| {
                    invalid(format!(
                        "structure binding selects missing declaration {}",
                        binding.struct_impl_hash
                    ))
                })?;
            let Row::Structure(structure) = &row.object().row else {
                return Err(invalid("structure binding pin requires a structure row"));
            };
            let declaration = StructureDeclaration::decode(manifest, &structure.canonical_declaration)?;
            if declaration.name != binding.name {
                return Err(invalid(format!(
                    "structure binding name {:?} does not agree with the declaration {:?}",
                    binding.name, declaration.name
                )));
            }
        }
    }

    // Layout uniqueness: one descriptor per type and target ABI profile.
    let mut layouts = BTreeMap::new();
    for node in graph.objects() {
        if let Row::StructureLayout(row) = &node.object().row {
            let profile = canonical_text(&row.target_abi_profile)?;
            let descriptor = canonical_text(&row.layout_descriptor)?;
            match layouts.entry((row.type_hash.as_str(), profile)) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(descriptor);
                }
                std::collections::btree_map::Entry::Occupied(entry) => {
                    if entry.get() != &descriptor {
                        return Err(invalid(format!(
                            "conflicting layout descriptors for type {} under one target profile",
                            row.type_hash
                        )));
                    }
                }
            }
        }
    }

    // Defensive by-value cycle scan. Exact-hash pins cannot form a cycle in a
    // hash-consistent graph because a declaration identity covers its pins;
    // this guard protects future descriptor forms that reference revisions
    // without pinning their identity.
    let mut edges = BTreeMap::new();
    for (hash, declaration) in &declarations {
        let mut targets = BTreeSet::new();
        for parent in &declaration.parents {
            targets.insert(parent.struct_impl_hash.as_str());
        }
        for field in &declaration.fields {
            if let Some(target) = structure_reference_hash(&field.r#type)? {
                targets.insert(target);
            }
        }
        edges.insert(hash.as_str(), targets);
    }
    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    for hash in edges.keys() {
        visit(hash, &edges, &mut visiting, &mut visited)?;
    }

    // Version rows must carry the selection digest of their exact selections.
    let mut function_bindings: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    let mut structure_bindings: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for node in graph.objects() {
        match &node.object().row {
            Row::Binding(binding) => function_bindings
                .entry(binding.version_hash.as_str())
                .or_default()
                .push(binding_row(binding)),
            Row::StructureBinding(binding) => structure_bindings
                .entry(binding.version_hash.as_str())
                .or_default()
                .push(structure_binding_row(binding)),
            _ => {}
        }
    }
    let empty: Vec<Value> = Vec::new();
    for node in graph.objects() {
        if let Row::Version(version) = &node.object().row {
            let functions = function_bindings.get(version.version_hash.as_str()).unwrap_or(&empty);
            let structures = structure_bindings
                .get(version.version_hash.as_str())
                .unwrap_or(&empty);
            let expected = selection_digest(&functions.iter().collect::<Vec<_>>(), &structures.iter().collect::<Vec<_>>())?;
            if expected != version.binding_hash {
                return Err(invalid(format!(
                    "version {} does not match its selection digest",
                    version.version_hash
                )));
            }
        }
    }
    Ok(())
}

fn visit<'a>(
    hash: &'a str,
    edges: &BTreeMap<&'a str, BTreeSet<&'a str>>,
    visiting: &mut BTreeSet<&'a str>,
    visited: &mut BTreeSet<&'a str>,
) -> Result<()> {
    if !visited.insert(hash) {
        return Ok(());
    }
    if !visiting.insert(hash) {
        return Err(invalid(format!("by-value structure cycle at {hash}")));
    }
    for target in edges.get(hash).into_iter().flatten() {
        if edges.contains_key(target) {
            visit(target, edges, visiting, visited)?;
        }
    }
    visiting.remove(hash);
    Ok(())
}

fn validate_member_kind(manifest: &Manifest, member: &Value) -> Result<()> {
    let name = member
        .as_str()
        .ok_or_else(|| invalid("structure type member kind must be a string"))?;
    if validate_structure_hash(name).is_ok() {
        return Ok(());
    }
    validate_scalar_field_type(manifest, name)
        .map_err(|_| invalid(format!("unknown structure type member kind {name:?}")))
}

fn canonical_text(value: &Value) -> Result<String> {
    let mut bytes = Vec::new();
    super::record::canonical_json(value, &mut bytes)?;
    Ok(String::from_utf8(bytes).map_err(|_| invalid("canonical JSON must be UTF-8"))?)
}

fn binding_row(binding: &super::graph::Binding) -> Value {
    json!({
        "version_hash": binding.version_hash,
        "interface_hash": binding.interface_hash,
        "arch": binding.arch,
        "os": binding.os,
        "impl_hash": binding.impl_hash,
    })
}

fn structure_binding_row(binding: &super::graph::StructureBinding) -> Value {
    json!({
        "version_hash": binding.version_hash,
        "name": binding.name,
        "struct_impl_hash": binding.struct_impl_hash,
    })
}
