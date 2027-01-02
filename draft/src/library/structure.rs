//! Canonical identities for the first structure declaration edition.

use super::{invalid, Package, Result, CALLABLE_EFFECTS_LANGUAGE_VERSION};
use proc_macro2::{TokenStream, TokenTree};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[path = "structure_sum.rs"]
mod sums;
pub use sums::sum_field;
pub use sums::sum_geometry;

/// Read a structure binding's target without changing legacy portable rows.
pub fn binding_scope(row: &Value) -> Result<(&str, &str)> {
    match (row.get("arch"), row.get("os")) {
        (None, None) => Ok(("", "")),
        (Some(_), Some(_)) => {
            let scope = super::target_scope(row)?;
            if scope == ("", "") {
                return Err(invalid("portable structure bindings omit arch and os"));
            }
            Ok(scope)
        }
        _ => Err(invalid("targeted structure bindings require both arch and os")),
    }
}

/// Prefer the narrowest applicable binding. Orthogonal partial matches conflict.
pub fn select_target<T>(
    target: (&str, &str),
    lookup: impl FnMut(&str, &str) -> Result<Option<T>>,
) -> Result<Option<T>> {
    super::select_target_binding(target, lookup, || {
        invalid("ambiguous architecture-only and OS-only structure bindings")
    })
}

/// Exact record type references are identifiers so native source stays a braced block.
pub fn source_record_pin(identifier: &str) -> Option<&str> {
    identifier.strip_prefix("Record_").filter(|hash| exact_digest(hash))
}

pub(crate) fn exact_digest(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub fn managed_region_pins(source: &str) -> Result<BTreeSet<(String, String)>> {
    fn scan(tokens: TokenStream, pins: &mut BTreeSet<(String, String)>) -> Result<()> {
        let tokens: Vec<_> = tokens.into_iter().collect();
        for (index, token) in tokens.iter().enumerate() {
            if let TokenTree::Group(group) = token {
                scan(group.stream(), pins)?;
            }
            if !matches!(token, TokenTree::Ident(name) if name == "region_admit")
                || index.checked_sub(1).is_some_and(|previous| {
                    matches!(&tokens[previous], TokenTree::Punct(p) if matches!(p.as_char(), ':' | '.'))
                })
            {
                continue;
            }
            let Some(TokenTree::Group(group)) = tokens.get(index + 1) else { continue };
            if group.delimiter() != proc_macro2::Delimiter::Parenthesis {
                continue;
            }
            let mut args = group.stream().into_iter();
            let mut pin = || -> Result<String> {
                if let (Some(TokenTree::Literal(literal)), Some(TokenTree::Punct(comma))) =
                    (args.next(), args.next())
                {
                    let literal = literal.to_string();
                    if let Some(hash) = literal.strip_prefix('"').and_then(|value| value.strip_suffix('"')) {
                        if comma.as_char() == ',' && exact_digest(hash) {
                            return Ok(hash.into());
                        }
                    }
                }
                Err(invalid("region admission requires exact domain and record digest literals"))
            };
            pins.insert((pin()?, pin()?));
        }
        Ok(())
    }

    let mut pins = BTreeSet::new();
    if source.contains("region_admit") {
        let tokens = source.parse().map_err(|error| invalid(format!("invalid managed region source: {error}")))?;
        scan(tokens, &mut pins)?;
    }
    Ok(pins)
}

pub fn contains_named_source_record(tokens: TokenStream) -> bool {
    let tokens: Vec<_> = tokens.into_iter().collect();
    tokens.iter().any(|token| {
        matches!(token, TokenTree::Group(group)
        if contains_named_source_record(group.stream()))
    }) || tokens.windows(3).any(|window| {
        matches!(window,
            [TokenTree::Ident(name), TokenTree::Punct(a), TokenTree::Punct(b)]
                if name == "record" && a.as_char() == ':' && b.as_char() == ':')
    })
}

/// Read exact record pins from code tokens, skipping comments and literals.
pub fn body_record_pins(source: &str) -> Result<BTreeSet<String>> {
    fn scan(tokens: TokenStream, pins: &mut BTreeSet<String>) {
        for token in tokens {
            match token {
                TokenTree::Group(group) => scan(group.stream(), pins),
                TokenTree::Ident(ident) => {
                    if let Some(hash) = source_record_pin(&ident.to_string()) {
                        pins.insert(hash.into());
                    }
                }
                _ => {}
            }
        }
    }
    let mut pins = BTreeSet::new();
    if source.contains("Record_") {
        let tokens = source
            .parse()
            .map_err(|error| invalid(format!("invalid record source: {error}")))?;
        scan(tokens, &mut pins);
    }
    Ok(pins)
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyPolicy {
    Copyable,
    Forbidden,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: MemberType,
}

/// The ownership role of an exact record receiver. The role is a typed
/// semantic fact of a receiver operand: an owned value handed to the call,
/// a shared borrow, or an exclusive borrow. The canonical AST stores it as
/// part of receiver-call identity, so the serialization is part of the
/// wire format.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiverMode {
    Owned,
    Shared,
    Exclusive,
}

pub fn receiver_type(kind: &Value) -> Option<(&str, ReceiverMode)> {
    pinned_receiver_type(kind, "struct_impl_hash")
}

/// Read a receiver pin using the adopting profile's exact structure type.
pub fn exact_receiver_type(kind: &Value) -> Option<(&str, ReceiverMode)> {
    pinned_receiver_type(kind, "type_hash")
}

fn pinned_receiver_type<'a>(kind: &'a Value, key: &str) -> Option<(&'a str, ReceiverMode)> {
    let owned = |kind: &'a Value| -> Option<&'a str> {
        kind.as_object()
            .filter(|fields| fields.len() == 1)?
            .get(key)?
            .as_str()
    };
    if let Some(hash) = owned(kind) {
        return Some((hash, ReceiverMode::Owned));
    }
    let fields = kind.as_object().filter(|fields| fields.len() == 2)?;
    let mode = match fields.get("borrow")?.as_str()? {
        "shared" => ReceiverMode::Shared,
        "exclusive" => ReceiverMode::Exclusive,
        _ => return None,
    };
    Some((owned(fields.get("type")?)?, mode))
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum MemberType {
    Scalar(String),
    FixedArray { fixed_array: FixedScalarArray },
    Structure { struct_impl_hash: String },
    Constant { constant_hash: String },
}

/// An inline array of C-layout scalar elements in exact unified declarations.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FixedScalarArray {
    pub element: String,
    pub length: u64,
}

impl FixedScalarArray {
    /// Compute the selected C scalar array geometry without allocating elements.
    pub(crate) fn c_geometry(&self) -> Result<(u64, u64)> {
        let (_, stride, alignment) = super::c_scalar_type(&self.element)
            .ok_or_else(|| invalid("fixed structure array element lacks a C layout"))?;
        let size = stride.checked_mul(self.length)
            .filter(|size| (1..=i64::MAX as u64).contains(size))
            .ok_or_else(|| invalid("fixed structure array has zero or unrepresentable extent"))?;
        Ok((size, alignment))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Parent {
    pub name: String,
    pub struct_impl_hash: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceProfile {
    LinuxFileDescriptor,
    DarwinFileDescriptor,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    pub field: String,
    pub profile: ResourceProfile,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub name: String,
    pub payload: Vec<String>,
}

/// Layout of the declaration-ordered u32 discriminant and optional payload union.
pub fn variant_layout(variants: &[Variant]) -> Result<super::RecordLayout> {
    let mut payload_size = 0;
    let mut payload_alignment = 1;
    for variant in variants {
        let fields = variant.payload.iter().map(|kind| {
            super::c_scalar_type(kind).map(|(_, size, alignment)| (size, alignment))
                .ok_or_else(|| invalid("invalid enum layout payload"))
        }).collect::<Result<Vec<_>>>()?;
        let payload = super::c_abi::record_layout(fields)?;
        payload_size = payload_size.max(payload.size);
        payload_alignment = payload_alignment.max(payload.alignment);
    }
    let union = super::c_abi::record_layout([(payload_size, payload_alignment)])?;
    let entries = [(4, 4), (union.size, union.alignment)];
    super::c_abi::record_layout(entries.into_iter().take(if payload_size == 0 { 1 } else { 2 }))
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    pub name: String,
    pub fields: Vec<Field>,
    pub parents: Vec<Parent>,
    pub copy_policy: CopyPolicy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cleanup: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<Resource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variants: Option<Vec<Variant>>,
}

pub(crate) fn validate_variants(variants: &[Variant]) -> Result<()> {
    if variants.is_empty() || u32::try_from(variants.len()).is_err() {
        return Err(invalid("enum requires a nonempty variant list that fits U32"));
    }
    let mut names = BTreeSet::new();
    for variant in variants {
        if !identifier(&variant.name) || !names.insert(&variant.name) {
            return Err(invalid(format!("invalid or duplicate enum variant {}", variant.name)));
        }
        if variant.payload.iter().any(|kind| {
            kind != "Bool" && (super::scalar_integer_kind(kind).is_none()
                || super::c_scalar_type(kind).is_none())
        }) {
            return Err(invalid("enum payloads require fixed-width integer or Bool types"));
        }
    }
    Ok(())
}

pub(crate) fn identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// The owner is a package path, so a segment can start with a digit
/// or contain hyphens. The declared type itself is a source identifier.
pub fn qualified_name(name: &str) -> bool {
    let Some((owner, local)) = name.rsplit_once('.') else { return false };
    identifier(local) && owner.split('.').all(|segment| {
        segment.split('-').all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
    })
}

pub(crate) fn hash(domain: &str, value: &Value) -> Result<String> {
    let mut material = Vec::new();
    super::record::canonical_json(value, &mut material)?;
    let mut digest = Sha256::new();
    digest.update(domain);
    digest.update(b"\0");
    digest.update(CALLABLE_EFFECTS_LANGUAGE_VERSION);
    digest.update(b"\0");
    digest.update(material);
    Ok(format!("{:x}", digest.finalize()))
}

struct MemberIdentity {
    shape: Value,
    ty: Value,
}

impl Declaration {
    pub fn dependencies(&self) -> impl Iterator<Item = &str> {
        self.parents
            .iter()
            .map(|parent| parent.struct_impl_hash.as_str())
            .chain(self.fields.iter().filter_map(|field| match &field.kind {
                MemberType::Structure { struct_impl_hash } => Some(struct_impl_hash.as_str()),
                MemberType::Scalar(_) | MemberType::Constant { .. } | MemberType::FixedArray { .. } => None,
            }))
    }

    pub fn constants(&self) -> impl Iterator<Item = &str> {
        self.fields.iter().filter_map(|field| match &field.kind {
            MemberType::Constant { constant_hash } => Some(constant_hash.as_str()),
            _ => None,
        })
    }

    pub(crate) fn check_copy_policy(
        &self,
        mut resolve: impl FnMut(&str) -> Result<Self>,
        mut resolve_constant: impl FnMut(&str) -> Result<super::constant::Declaration>,
    ) -> Result<()> {
        if self.copy_policy == CopyPolicy::Copyable {
            let members = self.parents.iter()
                .map(|parent| (parent.name.as_str(), parent.struct_impl_hash.as_str()))
                .chain(self.fields.iter().filter_map(|field| match &field.kind {
                    MemberType::Structure { struct_impl_hash } => {
                        Some((field.name.as_str(), struct_impl_hash.as_str()))
                    }
                    MemberType::Scalar(_) | MemberType::Constant { .. } | MemberType::FixedArray { .. } => None,
                }));
            for (name, hash) in members {
                if resolve(hash)?.copy_policy != CopyPolicy::Copyable {
                    return Err(invalid(format!(
                        "structure {} declares copyable but member {name} has copy policy forbidden",
                        self.name
                    )));
                }
            }
        }
        for hash in self.constants() {
            let super::constant::Declaration::Enum { copy_policy, .. } = resolve_constant(hash)? else {
                return Err(invalid("structure fields require an enum declaration, not a literal constant"));
            };
            if self.copy_policy == CopyPolicy::Copyable && copy_policy != CopyPolicy::Copyable {
                return Err(invalid(format!(
                    "structure {} declares copyable but enum {hash} has copy policy forbidden",
                    self.name
                )));
            }
        }
        Ok(())
    }

    pub(crate) fn check_inherited_field_names(
        &self,
        mut resolve: impl FnMut(&str) -> Result<Self>,
    ) -> Result<()> {
        if self.fields.is_empty() {
            return Ok(());
        }
        let own: BTreeSet<_> = self.fields.iter().map(|field| field.name.as_str()).collect();
        let mut pending: Vec<_> = self.parents
            .iter()
            .rev()
            .map(|parent| parent.struct_impl_hash.clone())
            .collect();
        let mut seen = BTreeSet::new();
        while let Some(hash) = pending.pop() {
            if !seen.insert(hash.clone()) {
                continue;
            }
            let parent = resolve(&hash)?;
            if let Some(field) = parent.fields.iter().find(|field| own.contains(field.name.as_str()))
            {
                return Err(invalid(format!(
                    "structure {} redefines inherited field {}",
                    self.name, field.name
                )));
            }
            pending.extend(parent.parents.into_iter().rev().map(|parent| parent.struct_impl_hash));
        }
        Ok(())
    }

    pub(crate) fn record_members(&self) -> Result<Vec<MemberType>> {
        self.members_for_layout(false)
    }

    pub(crate) fn members_for_layout(&self, words: bool) -> Result<Vec<MemberType>> {
        if !qualified_name(&self.name) {
            return Err(invalid("structure name must be qualified"));
        }
        if self.variants.is_some() {
            return Err(invalid("expected a record declaration"));
        }
        if let Some(cleanup) = &self.cleanup {
            if !identifier(cleanup) || self.copy_policy != CopyPolicy::Forbidden {
                return Err(invalid("structure cleanup requires a local operation name and copy policy forbidden"));
            }
        }
        if let Some(resource) = &self.resource {
            let resource_type = match resource.profile {
                ResourceProfile::LinuxFileDescriptor | ResourceProfile::DarwinFileDescriptor => "I32",
            };
            let field = self.fields.iter().find(|field| field.name == resource.field);
            if self.copy_policy != CopyPolicy::Forbidden
                || self.cleanup.is_none()
                || !matches!(field, Some(Field { kind: MemberType::Scalar(kind), .. }) if kind == resource_type)
            {
                return Err(invalid(format!(
                    "resource ownership requires copy policy forbidden, cleanup, and a {resource_type} own field"
                )));
            }
        }
        let mut names = BTreeSet::new();
        for name in self
            .parents
            .iter()
            .map(|parent| &parent.name)
            .chain(self.fields.iter().map(|field| &field.name))
        {
            if !identifier(name) || !names.insert(name) {
                return Err(invalid(format!(
                    "invalid or duplicate structure member {name}"
                )));
            }
        }
        if self.fields.is_empty() && self.parents.is_empty() {
            return Err(invalid("C representation requires a nonempty record"));
        }
        let members: Vec<_> = self.parents.iter().map(|parent| {
            MemberType::Structure { struct_impl_hash: parent.struct_impl_hash.clone() }
        }).chain(self.fields.iter().map(|field| field.kind.clone())).collect();
        for member in &members {
            match member {
                MemberType::Scalar(kind) if super::c_scalar_type(kind).is_none()
                    && !(words && (matches!(kind.as_str(), "IWord" | "UWord") || sum_field(kind).is_some())) => {
                    return Err(invalid(format!("unsupported structure field type {kind}")));
                }
                MemberType::FixedArray { fixed_array } => { fixed_array.c_geometry()?; }
                _ => {}
            }
        }
        Ok(members)
    }

    pub(crate) fn rows(
        &self,
        mut resolve: impl FnMut(&str) -> Result<(String, String)>,
    ) -> Result<(Value, Value)> {
        if !qualified_name(&self.name) {
            return Err(invalid("structure name must be qualified"));
        }
        if let Some(variants) = &self.variants {
            if !self.fields.is_empty() || !self.parents.is_empty()
                || self.cleanup.is_some() || self.resource.is_some() || self.contract_hash.is_some()
            {
                return Err(invalid("enum requires variants and cannot declare fields, parents, cleanup, resource, or state contracts"));
            }
            validate_variants(variants)?;
            let payloads: Vec<_> = variants.iter().map(|variant| &variant.payload).collect();
            let identity_hash = hash("llmlang-structure-shape/v1", &json!(["enum", payloads]))?;
            let type_hash = hash("llmlang-structure-type/v2", &json!([identity_hash, payloads]))?;
            let declaration = serde_json::to_value(self)?;
            let struct_impl_hash = hash("llmlang-structure-declaration/v1", &json!([type_hash, declaration]))?;
            return Ok((
                json!({"struct_impl_hash": struct_impl_hash, "type_hash": type_hash, "canonical_declaration": declaration}),
                json!({"type_hash": type_hash, "identity_hash": identity_hash, "aggregate_kind": "enum",
                    "ordered_member_types": payloads}),
            ));
        }
        let mut structural_member = |hash: &str| -> Result<MemberIdentity> {
            let (identity, ty) = resolve(hash)?;
            Ok(MemberIdentity {
                shape: json!({"identity_hash": identity}),
                ty: json!({"type_hash": ty}),
            })
        };
        let mut members = Vec::new();
        for member in self.record_members()? {
            members.push(match member {
                MemberType::Scalar(kind) => MemberIdentity { shape: json!(kind), ty: json!(kind) },
                MemberType::FixedArray { .. } => return Err(invalid("fixed structure arrays require unified exact-layout declarations")),
                MemberType::Structure { struct_impl_hash } => structural_member(&struct_impl_hash)?,
                MemberType::Constant { constant_hash } => MemberIdentity {
                    shape: json!({"constant_hash": constant_hash}),
                    ty: json!({"constant_hash": constant_hash}),
                },
            });
        }
        let shape: Vec<_> = members.iter().map(|member| &member.shape).collect();
        let types: Vec<_> = members.iter().map(|member| &member.ty).collect();
        let identity_hash = hash("llmlang-structure-shape/v1", &json!(["struct", shape]))?;
        let type_hash = hash("llmlang-structure-type/v2", &json!([identity_hash, types]))?;
        let declaration = serde_json::to_value(self)?;
        let mut row = json!({"type_hash": type_hash, "canonical_declaration": declaration});
        if let Some(contract) = &self.contract_hash {
            row["contract_hash"] = json!(contract);
        }
        let struct_impl_hash = hash(
            "llmlang-structure-declaration/v1",
            &json!([type_hash, declaration]),
        )?;
        row["struct_impl_hash"] = json!(struct_impl_hash);
        Ok((
            row,
            json!({"type_hash": type_hash, "identity_hash": identity_hash, "aggregate_kind": "struct",
                "ordered_member_types": types}),
        ))
    }
}

impl Package {
    /// Stage a canonical record declaration using exact already-admitted member pins.
    pub fn stage_structure(&mut self, declaration: &Declaration) -> Result<String> {
        self.stage_structure_with_dependencies(declaration, &[])
    }

    /// Resolve structure pins against the package and its selected dependency tables.
    pub fn stage_structure_with_dependencies(
        &mut self,
        declaration: &Declaration,
        dependencies: &[&super::Tables],
    ) -> Result<String> {
        if self.manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION {
            return Err(invalid(
                "structure declarations require the callable-effects edition",
            ));
        }
        let resolve = |hash: &str| {
            std::iter::once(&self.tables)
                .chain(dependencies.iter().copied())
                .find_map(|tables| Some((tables, tables.get("structures")?.get(hash)?)))
                .ok_or_else(|| invalid(format!("missing structure pin {hash}")))
        };
        let resolve_declaration = |hash: &str| {
            let (_, row) = resolve(hash)?;
            Ok(serde_json::from_value(row["canonical_declaration"].clone())?)
        };
        let resolve_constant = |hash: &str| {
            let row = std::iter::once(&self.tables)
                .chain(dependencies.iter().copied())
                .find_map(|tables| tables.get("constants")?.get(hash))
                .ok_or_else(|| invalid(format!("missing enum constant pin {hash}")))?;
            Ok(serde_json::from_value(row["canonical_declaration"].clone())?)
        };
        declaration.check_copy_policy(resolve_declaration, resolve_constant)?;
        declaration.check_inherited_field_names(resolve_declaration)?;
        let (declaration, ty) = declaration.rows(|hash| {
            let (tables, nested) = resolve(hash)?;
            let nested_type = nested["type_hash"]
                .as_str()
                .ok_or_else(|| invalid("missing structure type"))?;
            let ty = tables
                .get("structure_types")
                .and_then(|types| types.get(nested_type))
                .ok_or_else(|| invalid("unresolved structure type"))?;
            let identity = ty["identity_hash"]
                .as_str()
                .ok_or_else(|| invalid("missing structural identity"))?;
            Ok((identity.into(), nested_type.into()))
        })?;
        let declaration_hash = declaration["struct_impl_hash"].as_str().unwrap().to_owned();
        let type_hash = ty["type_hash"].as_str().unwrap().to_owned();
        for (table, key, value) in [
            ("structure_types", &type_hash, &ty),
            ("structures", &declaration_hash, &declaration),
        ] {
            if self.tables[table]
                .get(key)
                .is_some_and(|existing| existing != value)
            {
                return Err(invalid(format!("conflicting structure identity {key}")));
            }
        }
        self.tables
            .get_mut("structure_types")
            .unwrap()
            .insert(type_hash, ty);
        self.tables
            .get_mut("structures")
            .unwrap()
            .insert(declaration_hash.clone(), declaration);
        Ok(declaration_hash)
    }
}

/// Validate declarations in by-value dependency order and derive target layouts.
pub(crate) fn resolve_graph(
    graph: &super::Graph,
) -> Result<std::collections::BTreeMap<String, super::RecordLayout>> {
    use super::{c_abi, Row};
    use std::collections::BTreeMap;

    let mut declarations = BTreeMap::<&str, (&super::Structure, Declaration)>::new();
    for node in graph.objects() {
        if let Row::Structure(row) = &node.object().row {
            let declaration: Declaration =
                serde_json::from_value(row.canonical_declaration.clone())?;
            if row.contract_hash != declaration.contract_hash {
                return Err(invalid(
                    "structure row and declaration disagree on contract attachment",
                ));
            }
            if let Some(hash) = &row.contract_hash {
                super::state_contract::check_structure_attachment(graph, hash, &declaration)?;
            }
            declarations.insert(&row.struct_impl_hash, (row, declaration));
        }
    }
    for node in graph.objects() {
        if let Row::StructureBinding(binding) = &node.object().row {
            let (_, declaration) = declarations.get(binding.struct_impl_hash.as_str())
                .ok_or_else(|| invalid("structure binding requires an exact declaration"))?;
            if binding.name != declaration.name {
                return Err(invalid("selected structure name does not match the declaration"));
            }
        }
    }

    let mut remaining = BTreeMap::new();
    let mut dependents = BTreeMap::<&str, Vec<&str>>::new();
    let mut ready = BTreeSet::new();
    for (&hash, (_, declaration)) in &declarations {
        let dependencies: BTreeSet<_> = declaration.dependencies().collect();
        if dependencies.is_empty() {
            ready.insert(hash);
        }
        remaining.insert(hash, dependencies.len());
        for dependency in dependencies {
            if declaration.parents.iter().any(|parent| parent.struct_impl_hash == dependency)
                && declarations.get(dependency).is_some_and(|(_, item)| item.variants.is_some())
            {
                return Err(invalid("an enum cannot be a parent subobject"));
            }
            if !declarations.contains_key(dependency) {
                return Err(invalid(format!("missing structure pin {dependency}")));
            }
            dependents.entry(dependency).or_default().push(hash);
        }
    }

    let mut layouts = BTreeMap::<String, super::RecordLayout>::new();
    let constants = graph.objects().filter_map(|node| match &node.object().row {
        Row::Constant(row) => Some((
            row.constant_hash.as_str(),
            serde_json::from_value::<super::constant::Declaration>(row.canonical_declaration.clone()),
        )),
        _ => None,
    }).map(|(hash, declaration)| Ok((hash, declaration?)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    let mut constant_layouts = BTreeMap::new();
    let mut types = BTreeMap::<&str, (&str, &str)>::new();
    while let Some(hash) = ready.pop_first() {
        let (row, declaration) = &declarations[hash];
        declaration.check_copy_policy(
            |member| Ok(declarations[member].1.clone()),
            |hash| constants.get(hash).cloned().ok_or_else(|| invalid(format!("missing enum constant pin {hash}"))),
        )?;
        for hash in declaration.constants() {
            if !constant_layouts.contains_key(hash) {
                let super::constant::Declaration::Enum { variants, .. } = &constants[hash] else {
                    unreachable!("validated enum member")
                };
                constant_layouts.insert(hash.to_owned(), variant_layout(variants)?);
            }
        }
        declaration.check_inherited_field_names(|parent| Ok(declarations[parent].1.clone()))?;
        let ty = graph
            .get("structure_types", &[&row.type_hash])
            .ok_or_else(|| invalid(format!("missing structure type {}", row.type_hash)))?;
        let Row::StructureType(ty) = &ty.object().row else {
            unreachable!()
        };
        let (expected, expected_type) = declaration.rows(|dependency| {
            let (identity, ty) = types[dependency];
            Ok((identity.into(), ty.into()))
        })?;
        if expected["struct_impl_hash"] != row.struct_impl_hash
            || expected["canonical_declaration"] != row.canonical_declaration
            || expected_type["type_hash"] != ty.type_hash
            || expected_type["identity_hash"] != ty.identity_hash
            || expected_type["aggregate_kind"] != ty.aggregate_kind
            || expected_type["ordered_member_types"].as_array() != Some(&ty.ordered_member_types)
        {
            return Err(invalid(format!(
                "structure declaration or type identity mismatch {hash}"
            )));
        }
        types.insert(hash, (&ty.identity_hash, &ty.type_hash));
        if let Some(variants) = &declaration.variants {
            if !layouts.contains_key(&ty.type_hash) {
                layouts.insert(ty.type_hash.clone(), variant_layout(variants)?);
            }
        } else if !layouts.contains_key(&ty.type_hash) {
            let fields = ty.ordered_member_types.iter().map(|member| {
                if let Some(kind) = member.as_str() {
                    let (_, size, alignment) =
                        super::c_scalar_type(kind).expect("validated scalar field");
                    return (size, alignment);
                }
                let inner = if let Some(hash) = member["constant_hash"].as_str() {
                    &constant_layouts[hash]
                } else {
                    &layouts[member["type_hash"].as_str().expect("validated nested type")]
                };
                (inner.size, inner.alignment)
            });
            layouts.insert(ty.type_hash.clone(), c_abi::record_layout(fields)?);
        }
        for dependent in dependents.get(hash).into_iter().flatten() {
            let count = remaining.get_mut(dependent).expect("known structure");
            *count -= 1;
            if *count == 0 {
                ready.insert(dependent);
            }
        }
    }
    if types.len() != declarations.len() {
        return Err(invalid("cyclic by-value structure declarations"));
    }
    let reachable_types: BTreeSet<_> = types.values().map(|(_, ty)| *ty).collect();
    for node in graph.objects() {
        match &node.object().row {
            Row::StructureType(row) if !reachable_types.contains(row.type_hash.as_str()) => {
                return Err(invalid(format!(
                    "structure type {} has no declaration",
                    row.type_hash
                )));
            }
            Row::StructureBinding(row) => {
                if !declarations
                    .get(row.struct_impl_hash.as_str())
                    .is_some_and(|(_, declaration)| declaration.name == row.name)
                {
                    return Err(invalid(
                        "selected structure name does not match the declaration",
                    ));
                }
            }
            Row::StructureLayout(row) => {
                let profile = json!({"abi": super::LINUX_X86_64_C_ABI, "version": 1});
                let layout = layouts
                    .get(&row.type_hash)
                    .ok_or_else(|| invalid("C layout requires an admitted C structure type"))?;
                let descriptor = serde_json::to_value(layout)?;
                let identity = hash(
                    "llmlang-structure-layout/v1",
                    &json!([row.type_hash, profile, descriptor]),
                )?;
                if row.layout_hash != identity
                    || row.target_abi_profile != profile
                    || row.layout_descriptor != descriptor
                {
                    return Err(invalid(
                        "structure layout does not match the selected ABI profile",
                    ));
                }
            }
            _ => {}
        }
    }
    Ok(layouts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_names_and_local_type_names_use_distinct_rules() {
        assert!(qualified_name("0010-balance-transfer.Account"));
        assert!(qualified_name("pkg.inner.Record_2"));
        for name in ["Account", ".Account", "a..Account", "a-.Account",
                     "a/b.Account", "pkg.2Account", "pkg.bad-name"] {
            assert!(!qualified_name(name), "{name}");
        }
    }

    #[test]
    fn package_admission_rejects_an_invalid_copy_guarantee() {
        let edition = CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let mut package = Package::empty(super::super::Manifest {
            language_version: edition.into(),
            language_component_registry_digest: super::super::language_component_registry_digest(),
            dependencies: Default::default(),
        });
        let owned = package.stage_structure(&serde_json::from_value(json!({
            "name": "records.Owned", "parents": [],
            "fields": [{"name": "value", "type": "I64"}], "copy_policy": "forbidden",
        })).unwrap()).unwrap();
        let invalid: Declaration = serde_json::from_value(json!({
            "name": "records.Invalid", "parents": [],
            "fields": [{"name": "owned", "type": {"struct_impl_hash": owned}}],
            "copy_policy": "copyable",
        })).unwrap();
        let member = &package.tables["structures"][&owned];
        let member_type = member["type_hash"].as_str().unwrap();
        let identity = package.tables["structure_types"][member_type]["identity_hash"]
            .as_str().unwrap();
        // Generate the correct identities without using the validating authoring API.
        let (row, ty) = invalid.rows(|_| Ok((identity.into(), member_type.into()))).unwrap();
        package.tables.get_mut("structure_types").unwrap()
            .insert(ty["type_hash"].as_str().unwrap().into(), ty);
        package.tables.get_mut("structures").unwrap()
            .insert(row["struct_impl_hash"].as_str().unwrap().into(), row);
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("package");
        super::super::save(&path, &package, Default::default()).unwrap();
        let error = super::super::load_graph(&path, &[edition], Default::default()).unwrap_err();
        assert!(error.to_string().contains("member owned has copy policy forbidden"), "{error}");
    }
}
