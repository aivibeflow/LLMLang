//! Exact record layout derivation for the adopting ADR-068 profile.
//!
//! The legacy package graph does not read or write these identities.

use super::c_abi::{record_layout, RecordLayout, LINUX_X86_64_C_ABI, MACOS_AARCH64_C_ABI};
use super::{c_scalar_type, constant, invalid, Result, Tables};
use super::structure::{exact_digest, variant_layout, Declaration, MemberType};
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

mod abi_profile;
mod static_image;
pub use abi_profile::{AbiWordLayout, AbiWordWidth};

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TargetAbiProfile {
    pub abi: String,
    pub version: u64,
}

impl TargetAbiProfile {
    pub(crate) fn validate(&self) -> Result<()> {
        if self.abi.is_empty() || self.abi.contains(':') || self.version == 0 {
            return Err(invalid("invalid structure binding target ABI profile"));
        }
        Ok(())
    }

    pub fn binding_key(&self, version_hash: &str, name: &str) -> Result<String> {
        self.validate()?;
        Ok(format!(
            "{version_hash}:{name}:{}:{}",
            self.abi, self.version
        ))
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ByteOrder {
    Le,
    Be,
    Net,
    Host,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct FieldOptions {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    byte_order: Option<ByteOrder>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    layout_hash: Option<String>,
}

fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    input: D,
) -> std::result::Result<Option<T>, D::Error> {
    T::deserialize(input).map(Some)
}

/// Authored options. Deserialize the source directly to detect duplicate names.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct FieldLayouts(BTreeMap<String, FieldOptions>);

impl<'de> Deserialize<'de> for FieldLayouts {
    fn deserialize<D: Deserializer<'de>>(input: D) -> std::result::Result<Self, D::Error> {
        struct Fields;

        impl<'de> Visitor<'de> for Fields {
            type Value = FieldLayouts;

            fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
                out.write_str("named structure field layout options")
            }

            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut fields = BTreeMap::new();
                while let Some((name, options)) = map.next_entry::<String, FieldOptions>()? {
                    if fields.insert(name.clone(), options).is_some() {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate layout field {name}"
                        )));
                    }
                }
                Ok(FieldLayouts(fields))
            }
        }

        input.deserialize_map(Fields)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct Descriptor {
    #[serde(flatten)]
    geometry: RecordLayout,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    fields: BTreeMap<String, FieldOptions>,
}

/// A derived layout for an admitted declaration and target profile.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ExactLayout {
    layout_hash: String,
    struct_impl_hash: String,
    target_abi_profile: TargetAbiProfile,
    layout_descriptor: Descriptor,
}

impl ExactLayout {
    /// Derive geometry after logical declaration admission.
    ///
    /// The caller must supply the exact declaration identified by the given
    /// hash. Nested layouts must themselves have been derived and admitted.
    pub fn derive_record<'a>(
        struct_impl_hash: &str,
        declaration: &Declaration,
        profile: TargetAbiProfile,
        options: FieldLayouts,
        resolve_nested: impl Fn(&str) -> Option<&'a Self>,
    ) -> Result<Self> {
        Self::derive_record_with_enums(struct_impl_hash, declaration, profile, options,
            resolve_nested, |_| Ok(None))
    }

    /// Ordinary unified records may carry ADR-066 enum fields. A resolver
    /// must verify and derive the exact nominal enum row for the field.
    pub fn derive_record_with_enums<'a>(
        struct_impl_hash: &str,
        declaration: &Declaration,
        profile: TargetAbiProfile,
        options: FieldLayouts,
        resolve_nested: impl Fn(&str) -> Option<&'a Self>,
        resolve_enum: impl Fn(&str) -> Result<Option<RecordLayout>>,
    ) -> Result<Self> {
        if !exact_digest(struct_impl_hash) {
            return Err(invalid(
                "exact layout requires a structure declaration digest",
            ));
        }
        use super::structure::ResourceProfile;
        let descriptor = match (profile.abi.as_str(), profile.version) {
            (LINUX_X86_64_C_ABI, 1) => ResourceProfile::LinuxFileDescriptor,
            (MACOS_AARCH64_C_ABI, 1) => ResourceProfile::DarwinFileDescriptor,
            _ => return Err(invalid("unsupported exact layout target ABI profile")),
        };
        if declaration.resource.as_ref().is_some_and(|r| r.profile != descriptor) {
            return Err(invalid("resource profile does not match exact layout target ABI"));
        }
        let mut options = options.0;
        let mut fields = BTreeMap::new();
        let mut dimensions = Vec::new();
        let names = declaration
            .parents
            .iter()
            .map(|parent| parent.name.as_str())
            .chain(declaration.fields.iter().map(|field| field.name.as_str()));
        for (name, member) in names.zip(declaration.members_for_layout(true)?) {
            let mut field = options.remove(name).unwrap_or_default();
            if field.byte_order.is_some()
                && !matches!(&member, MemberType::Scalar(kind) if matches!(kind.as_str(), "U16" | "U32" | "U64"))
            {
                return Err(invalid(format!(
                    "field {name} does not support a byte order"
                )));
            }
            if field.byte_order == Some(ByteOrder::Host) {
                field.byte_order = None;
            }
            let dimension = match &member {
                MemberType::Scalar(kind) => {
                    if field.layout_hash.is_some() {
                        return Err(invalid(format!(
                            "scalar field {name} cannot select a nested layout"
                        )));
                    }
                    // Apple arm64 fundamental data types, limited to the
                    // edition's fixed C scalar fields. Memory alignment is
                    // independent of ADR-073 formula 2 argument slots.
                    let geometry = if matches!(kind.as_str(), "IWord" | "UWord") {
                        let word = profile.word_layout()?;
                        Some((word.size_bytes().into(), word.alignment_bytes.into()))
                    } else if profile.abi == MACOS_AARCH64_C_ABI {
                        match kind.as_str() {
                            "Bool" | "I8" | "U8" => Some((1, 1)),
                            "I16" | "U16" => Some((2, 2)),
                            "I32" | "U32" | "F32" => Some((4, 4)),
                            "I64" | "U64" | "F64" => Some((8, 8)),
                            _ => None,
                        }
                    } else if matches!(kind.as_str(), "IWord" | "UWord") {
                        let word = profile.word_layout()?;
                        Some((word.size_bytes().into(), word.alignment_bytes.into()))
                    } else {
                        c_scalar_type(kind).map(|(_, size, alignment)| (size, alignment))
                    };
                    geometry
                        .ok_or_else(|| invalid(format!("unsupported exact layout scalar {kind}")))?
                }
                MemberType::FixedArray { fixed_array } => {
                    if profile.abi != LINUX_X86_64_C_ABI {
                        return Err(invalid("fixed array layout requires Linux x86-64 SysV"));
                    }
                    if field.layout_hash.is_some() {
                        return Err(invalid(format!("fixed array field {name} cannot select a nested layout")));
                    }
                    fixed_array.c_geometry()?
                }
                MemberType::Structure { struct_impl_hash } => {
                    let hash = field.layout_hash.as_deref().ok_or_else(|| {
                        invalid(format!("field {name} requires an exact nested layout"))
                    })?;
                    let nested = resolve_nested(hash).ok_or_else(|| {
                        invalid(format!("field {name} references missing layout {hash}"))
                    })?;
                    if nested.layout_hash != hash
                        || nested.struct_impl_hash != *struct_impl_hash
                        || nested.target_abi_profile != profile
                    {
                        return Err(invalid(format!(
                            "field {name} layout {hash} does not match declaration {struct_impl_hash} and the containing target ABI"
                        )));
                    }
                    let geometry = nested.geometry();
                    (geometry.size, geometry.alignment)
                }
                MemberType::Constant { constant_hash } => {
                    if field.layout_hash.is_some() {
                        return Err(invalid(format!("enum field {name} cannot select a nested layout")));
                    }
                    let geometry = resolve_enum(constant_hash)?.ok_or_else(|| invalid(format!(
                        "field {name} requires an unsupported exact layout member type"
                    )))?;
                    (geometry.size, geometry.alignment)
                }
            };
            dimensions.push(dimension);
            if field != FieldOptions::default() {
                fields.insert(name.to_owned(), field);
            }
        }
        if let Some((name, _)) = options.first_key_value() {
            return Err(invalid(format!("unknown structure layout field {name}")));
        }
        let layout_descriptor = Descriptor {
            geometry: record_layout(dimensions)?,
            fields,
        };
        let layout_hash = exact_hash(
            "llmlang-structure-layout/v2",
            &json!([struct_impl_hash, profile, layout_descriptor,]),
        )?;
        Ok(Self {
            layout_hash,
            struct_impl_hash: struct_impl_hash.into(),
            target_abi_profile: profile,
            layout_descriptor,
        })
    }

    pub fn layout_hash(&self) -> &str {
        &self.layout_hash
    }

    pub fn declaration_hash(&self) -> &str {
        &self.struct_impl_hash
    }

    pub fn target_abi_profile(&self) -> &TargetAbiProfile {
        &self.target_abi_profile
    }

    pub fn geometry(&self) -> &RecordLayout {
        &self.layout_descriptor.geometry
    }

    /// Resolve the encoding of a direct field of the corresponding declaration.
    pub fn field_byte_order(&self, field: &str) -> ByteOrder {
        self.layout_descriptor.fields.get(field)
            .and_then(|options| options.byte_order)
            .unwrap_or(ByteOrder::Host)
    }

    /// Resolve the exact layout selected for an inline record member.
    pub fn nested_layout_hash(&self, field: &str) -> Option<&str> {
        self.layout_descriptor.fields.get(field)?.layout_hash.as_deref()
    }

    pub fn type_hash(&self) -> Result<String> {
        exact_hash("llmlang-structure-type/v3", &json!([self.layout_hash]))
    }
}

fn exact_hash(domain: &str, value: &Value) -> Result<String> {
    let mut material = Vec::new();
    super::record::canonical_json(value, &mut material)?;
    let mut digest = Sha256::new();
    digest.update(domain);
    digest.update(b"\0");
    digest.update(material);
    Ok(format!("{:x}", digest.finalize()))
}

/// Derive a declaration row whose logical identity is independent of layouts.
pub fn exact_declaration_row(
    declaration: &Declaration,
    mut identity_of: impl FnMut(&str) -> Result<String>,
) -> Result<Value> {
    let shape = declaration
        .members_for_layout(true)?
        .into_iter()
        .map(|member| {
            Ok(match member {
                MemberType::Scalar(kind) => json!(kind),
                MemberType::FixedArray { fixed_array } => json!({"fixed_array": fixed_array}),
                MemberType::Structure { struct_impl_hash } => {
                    json!({"identity_hash": identity_of(&struct_impl_hash)?})
                }
                MemberType::Constant { constant_hash } => json!({"constant_hash": constant_hash}),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let identity_hash = exact_hash("llmlang-structure-shape/v2", &json!(["struct", shape]))?;
    let canonical_declaration = serde_json::to_value(declaration)?;
    let struct_impl_hash = exact_hash(
        "llmlang-structure-declaration/v2",
        &json!([canonical_declaration]),
    )?;
    let mut row = json!({"struct_impl_hash": struct_impl_hash, "identity_hash": identity_hash,
        "canonical_declaration": canonical_declaration});
    if let Some(contract) = &declaration.contract_hash {
        row["contract_hash"] = json!(contract);
    }
    Ok(row)
}

/// Postorder representation of an admitted closed static literal. Record
/// members are consumed in physical order, parents before fields.
#[derive(Clone, Debug)]
pub enum StaticPart {
    Scalar { kind: String, literal: String },
    Record { declaration: String, members: usize },
}

impl crate::Graph {
    /// Replay the same typed reader as admission without re-parsing source
    /// in the backend or resolving any structure by its display name.
    pub fn static_literals(&self) -> Result<BTreeMap<String, Vec<StaticPart>>> {
        let mut result = BTreeMap::new();
        let mut declarations = BTreeMap::new();
        for node in self.objects() {
            if let crate::Row::ExactStructure(row) = &node.object().row {
                declarations.insert(row.struct_impl_hash.as_str(), serde_json::from_value(row.canonical_declaration.clone())?);
            }
        }
        for node in self.objects() {
            if let crate::Row::StaticVariable(row) = &node.object().row {
                let mut parts = Vec::new();
                validate_static_initializer(&declarations, &row.struct_impl_hash, &row.canonical_initializer,
                    |part| parts.push(part))?;
                result.insert(node.object().storage_key.clone(), parts);
            }
        }
        Ok(result)
    }
}

/// Match an ADR-062 initializer against the exact declaration, following
/// each nested pin rather than looking up potentially ambiguous type names.
/// Consume the canonical spelling directly, so no expression parser can
/// accept a call, omitted field, alternate spelling or trailing expression.
fn validate_static_initializer(
    declarations: &BTreeMap<&str, Declaration>,
    structure: &str,
    mut input: &str,
    mut emit: impl FnMut(StaticPart),
) -> Result<()> {
    fn consume(input: &mut &str, expected: &str) -> Result<()> {
        *input = input.strip_prefix(expected).ok_or_else(|| {
            invalid(format!("static initializer expected {expected:?}"))
        })?;
        Ok(())
    }

    // One frame per nested literal, independent of the host call stack.
    let mut pending = vec![(structure, 0)];
    while let Some((pin, index)) = pending.pop() {
        let declaration = declarations.get(pin)
            .ok_or_else(|| invalid(format!("missing static structure declaration {pin}")))?;
        if index == 0 {
            if declaration.resource.is_some() || declaration.cleanup.is_some() {
                return Err(invalid("static initializer requires unsupported resource or cleanup obligations"));
            }
            consume(&mut input, declaration.name.rsplit('.').next().unwrap())?;
            consume(&mut input, " { ")?;
        }
        if index == declaration.parents.len() + declaration.fields.len() {
            emit(StaticPart::Record { declaration: pin.to_owned(), members: index });
            consume(&mut input, " }")?;
            continue;
        } else if index > 0 {
            consume(&mut input, ", ")?;
        }
        pending.push((pin, index + 1));
        if let Some(parent) = declaration.parents.get(index) {
            consume(&mut input, &parent.name)?;
            consume(&mut input, ": ")?;
            pending.push((&parent.struct_impl_hash, 0));
            continue;
        }
        let field = &declaration.fields[index - declaration.parents.len()];
        consume(&mut input, &field.name)?;
        consume(&mut input, ": ")?;
        match &field.kind {
            MemberType::Structure { struct_impl_hash } => pending.push((struct_impl_hash, 0)),
            MemberType::Constant { .. } => {
                return Err(invalid("unsupported static initializer field: ADR-062 excludes enum leaves"));
            }
            MemberType::FixedArray { .. } => {
                return Err(invalid("unsupported static initializer field: ADR-068 excludes fixed arrays from static initialization"));
            }
            MemberType::Scalar(kind) => {
                let end = input.find([',', ' ']).unwrap_or(input.len());
                let (literal, rest) = input.split_at(end);
                let value = match literal {
                    "true" => Value::Bool(true),
                    "false" => Value::Bool(false),
                    _ => Value::String(literal.into()),
                };
                super::constant::validate_literal(kind, &value)
                    .map_err(|error| invalid(format!("static initializer for {}: {error}", field.name)))?;
                emit(StaticPart::Scalar { kind: kind.clone(), literal: literal.into() });
                input = rest;
            }
        }
    }
    if !input.is_empty() {
        return Err(invalid("trailing text in static initializer"));
    }
    Ok(())
}

/// Validate the structural rows in a decoded exact-layout dependency graph.
///
/// The caller supplies the linked tables, including pinned declarations,
/// contracts, constants and versions. Independent layouts of a declaration
/// may coexist here. Apply the one-layout rule to the selected build roots.
pub fn admit_exact_structure_rows(tables: &Tables) -> Result<BTreeMap<String, ExactLayout>> {
    admit_structure_rows(tables, false)
}

pub fn admit_unified_structure_rows(tables: &Tables) -> Result<BTreeMap<String, ExactLayout>> {
    admit_structure_rows(tables, true)
}

/// Ordinary record layouts can embed the scalar tuples in ADR-066.
/// Specialized IO and state-view consumers still require unit-only enums.
pub fn record_enum_geometry(pin: &str, row: &Value) -> Result<RecordLayout> {
    let name = row["name"].as_str().ok_or_else(|| invalid("missing enum layout name"))?;
    let declaration = &row["canonical_declaration"];
    constant::validate_row(pin, name, declaration)?;
    match serde_json::from_value(declaration.clone())? {
        constant::Declaration::Enum { variants, .. } => variant_layout(&variants),
        _ => Err(invalid("expected an enum declaration for the record field")),
    }
}

pub fn unit_enum_geometry(pin: &str, row: &Value) -> Result<RecordLayout> {
    let name = row["name"].as_str().ok_or_else(|| invalid("missing enum layout name"))?;
    let declaration = &row["canonical_declaration"];
    constant::validate_row(pin, name, declaration)?;
    match serde_json::from_value(declaration.clone())? {
        constant::Declaration::Enum { variants, .. } if variants.iter().all(|variant| variant.payload.is_empty()) => {
            variant_layout(&variants)
        }
        _ => Err(invalid("exact unified record fields currently require a unit-only enum")),
    }
}

fn has_fixed_array(declaration: &Declaration) -> bool {
    declaration.fields.iter().any(|field| matches!(field.kind, MemberType::FixedArray { .. }))
}

fn admit_structure_rows(tables: &Tables, unified: bool) -> Result<BTreeMap<String, ExactLayout>> {
    let table = |name| {
        tables
            .get(name)
            .ok_or_else(|| invalid(format!("missing table {name}")))
    };
    let declarations = table("structures")?
        .iter()
        .map(|(hash, row)| {
            let declaration: Declaration =
                serde_json::from_value(row["canonical_declaration"].clone())?;
            Ok((hash.as_str(), declaration))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let contracts = table("contracts")?;
    let constants = table("constants")?;
    if !unified && declarations.values().any(|d| d.fields.iter().any(|field|
        matches!(&field.kind, MemberType::Scalar(kind) if matches!(kind.as_str(),"IWord"|"UWord")))) {
        return Err(invalid("word fields require unified exact-layout declarations"));
    }
    let arrays_present = declarations.values().any(has_fixed_array);
    if arrays_present && !unified {
        return Err(invalid("fixed structure arrays require unified exact-layout declarations"));
    }
    let declaration_dependencies = declarations
        .iter()
        .map(|(&hash, declaration)| (hash, declaration.dependencies().collect()))
        .collect();
    resolve_rows(
        declaration_dependencies,
        "structure declaration",
        |hash, identities: &BTreeMap<String, String>| {
            let declaration = &declarations[hash];
            let resolve = |pin: &str| Ok(declarations[pin].clone());
            declaration.check_copy_policy(resolve, |pin| {
                let constant = constants
                    .get(pin)
                    .ok_or_else(|| invalid(format!("missing enum constant pin {pin}")))?;
                Ok(serde_json::from_value(
                    constant["canonical_declaration"].clone(),
                )?)
            })?;
            declaration.check_inherited_field_names(resolve)?;
            if let Some(contract) = &declaration.contract_hash {
                if !contracts.contains_key(contract) {
                    return Err(invalid(format!(
                        "missing structure contract pin {contract}"
                    )));
                }
            }
            let expected = exact_declaration_row(declaration, |pin| Ok(identities[pin].clone()))?;
            if expected["struct_impl_hash"] != hash || tables["structures"][hash] != expected {
                return Err(invalid(format!(
                    "exact structure declaration identity mismatch {hash}"
                )));
            }
            Ok(expected["identity_hash"]
                .as_str()
                .expect("computed shape identity")
                .to_owned())
        },
    )?;

    if let Some(variables) = tables.get("static_variables") {
        for row in variables.values() {
            validate_static_initializer(
                &declarations,
                row["struct_impl_hash"].as_str().ok_or_else(|| invalid("missing static structure pin"))?,
                row["canonical_initializer"].as_str().ok_or_else(|| invalid("missing static initializer"))?,
                |_| {},
            )?;
        }
    }

    let layout_rows = table("structure_layouts")?;
    let options = layout_rows
        .iter()
        .map(|(hash, row)| {
            let fields = row["layout_descriptor"]
                .get("fields")
                .cloned()
                .unwrap_or_else(|| json!({}));
            Ok((
                hash.as_str(),
                serde_json::from_value::<FieldLayouts>(fields)?,
            ))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let layout_dependencies = options
        .iter()
        .map(|(&hash, fields)| {
            let dependencies = fields
                .0
                .values()
                .filter_map(|field| field.layout_hash.as_deref());
            (hash, dependencies.collect())
        })
        .collect();
    let layouts = resolve_rows(layout_dependencies, "structure layout", |hash, layouts| {
        let row = &layout_rows[hash];
        let struct_impl_hash = row["struct_impl_hash"]
            .as_str()
            .ok_or_else(|| invalid("missing exact structure declaration pin"))?;
        let declaration = declarations.get(struct_impl_hash).ok_or_else(|| {
            invalid(format!(
                "missing exact structure declaration {struct_impl_hash}"
            ))
        })?;
        let layout = ExactLayout::derive_record_with_enums(
            struct_impl_hash,
            declaration,
            serde_json::from_value(row["target_abi_profile"].clone())?,
            options[hash].clone(),
            |pin| layouts.get(pin),
            |pin| if unified {
                constants.get(pin).map(|row| record_enum_geometry(pin, row)).transpose()
            } else {
                Ok(None)
            },
        )?;
        if layout.layout_hash != hash || serde_json::to_value(&layout)? != *row {
            return Err(invalid(format!(
                "exact structure layout identity or geometry mismatch {hash}"
            )));
        }
        Ok(layout)
    })?;

    let mut types = BTreeMap::new();
    for (hash, row) in table("structure_types")? {
        let pin = row["layout_hash"]
            .as_str()
            .ok_or_else(|| invalid("missing exact type layout pin"))?;
        let layout = layouts
            .get(pin)
            .ok_or_else(|| invalid(format!("missing exact type layout {pin}")))?;
        if layout.type_hash()? != *hash || *row != json!({"type_hash": hash, "layout_hash": pin}) {
            return Err(invalid(format!(
                "exact structure type identity mismatch {hash}"
            )));
        }
        types.insert(hash.as_str(), layout);
    }
    let versions = table("versions")?;
    for (key, row) in table("structure_bindings")? {
        let version_hash = row["version_hash"]
            .as_str()
            .ok_or_else(|| invalid("missing structure binding version"))?;
        let name = row["structure_name"]
            .as_str()
            .ok_or_else(|| invalid("missing structure binding name"))?;
        let type_hash = row["type_hash"]
            .as_str()
            .ok_or_else(|| invalid("missing structure binding type"))?;
        let layout = types
            .get(type_hash)
            .ok_or_else(|| invalid(format!("missing exact bound type {type_hash}")))?;
        let target_abi_profile: TargetAbiProfile =
            serde_json::from_value(row["target_abi_profile"].clone())?;
        if arrays_present {
            let mut records = vec![layout.struct_impl_hash.as_str()];
            let mut visited = BTreeSet::new();
            while let Some(record) = records.pop() {
                if !visited.insert(record) {
                    continue;
                }
                let declaration = &declarations[record];
                if has_fixed_array(declaration) {
                    return Err(invalid("exact structure selection with a fixed array is unsupported"));
                }
                records.extend(declaration.dependencies());
            }
        }
        if !versions.contains_key(version_hash)
            || declarations[layout.struct_impl_hash.as_str()].name != name
            || layout.target_abi_profile != target_abi_profile
            || *key != target_abi_profile.binding_key(version_hash, name)?
            || *row
                != json!({"version_hash": version_hash, "structure_name": name,
                "target_abi_profile": target_abi_profile, "type_hash": type_hash})
        {
            return Err(invalid(format!("exact structure binding mismatch {key}")));
        }
    }
    Ok(layouts)
}

fn resolve_rows<T>(
    dependencies: BTreeMap<&str, BTreeSet<&str>>,
    kind: &str,
    mut admit: impl FnMut(&str, &BTreeMap<String, T>) -> Result<T>,
) -> Result<BTreeMap<String, T>> {
    let mut dependents = BTreeMap::<&str, Vec<&str>>::new();
    let mut remaining = BTreeMap::new();
    let mut ready = BTreeSet::new();
    for (&hash, pins) in &dependencies {
        remaining.insert(hash, pins.len());
        if pins.is_empty() {
            ready.insert(hash);
        }
        for &pin in pins {
            if !dependencies.contains_key(pin) {
                return Err(invalid(format!(
                    "{kind} {hash} references missing {kind} {pin}"
                )));
            }
            dependents.entry(pin).or_default().push(hash);
        }
    }
    let mut resolved = BTreeMap::new();
    while let Some(hash) = ready.pop_first() {
        resolved.insert(hash.to_owned(), admit(hash, &resolved)?);
        for &dependent in dependents.get(hash).into_iter().flatten() {
            let count = remaining.get_mut(dependent).expect("known row");
            *count -= 1;
            if *count == 0 {
                ready.insert(dependent);
            }
        }
    }
    if resolved.len() != dependencies.len() {
        return Err(invalid(format!("cyclic exact {kind} graph")));
    }
    Ok(resolved)
}

/// Check layouts selected by exact roots in a resolved build.
///
/// Each root carries the dependency path that selected it. The caller collects
/// function and call-edge roots. This function walks pinned inline layouts and
/// does not inspect unselected catalog rows.
pub fn check_layout_closure<'a>(
    roots: impl IntoIterator<Item = (&'a str, String)>,
    resolve: impl Fn(&str) -> Option<&'a ExactLayout>,
) -> Result<()> {
    let mut pending: Vec<_> = roots.into_iter().collect();
    let mut seen = BTreeSet::new();
    let mut selected = BTreeMap::new();
    while let Some((hash, path)) = pending.pop() {
        if !seen.insert(hash) {
            continue;
        }
        let layout = resolve(hash)
            .filter(|layout| layout.layout_hash == hash)
            .ok_or_else(|| invalid(format!("missing exact layout {hash} selected by {path}")))?;
        let key = (layout.struct_impl_hash.as_str(), &layout.target_abi_profile);
        if let Some((prior, prior_path)) = selected.insert(key, (hash, path.clone())) {
            return Err(invalid(format!(
                "conflicting layouts for declaration {} and ABI {} v{}: {prior} via {prior_path}, {hash} via {path}",
                key.0, key.1.abi, key.1.version,
            )));
        }
        for (field, options) in &layout.layout_descriptor.fields {
            if let Some(nested) = &options.layout_hash {
                pending.push((nested, format!("{path} -> {field}")));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structure::{CopyPolicy, Field, Parent};

    const INNER: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const OUTER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const OTHER: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

    fn profile() -> TargetAbiProfile {
        TargetAbiProfile {
            abi: LINUX_X86_64_C_ABI.into(),
            version: 1,
        }
    }

    fn scalar(name: &str, kind: &str) -> Field {
        Field {
            name: name.into(),
            kind: MemberType::Scalar(kind.into()),
        }
    }

    fn declaration(name: &str, fields: Vec<Field>) -> Declaration {
        Declaration {
            name: format!("example.{name}"),
            fields,
            parents: Vec::new(),
            copy_policy: CopyPolicy::Copyable,
            contract_hash: None,
            cleanup: None,
            resource: None,
            variants: None,
        }
    }

    fn options(source: &str) -> FieldLayouts {
        serde_json::from_str(source).unwrap()
    }

    #[test]
    fn record_words_keep_names_and_selected_geometry() -> Result<()> {
        let mut shapes = BTreeSet::new();
        for kind in ["IWord","UWord","I64","U64"] {
            let d = declaration("Slot",vec![scalar("tag","U8"),scalar("number",kind)]);
            let row = exact_declaration_row(&d, |_| unreachable!())?;
            assert!(shapes.insert(row["identity_hash"].as_str().unwrap().to_owned()));
            let pin = row["struct_impl_hash"].as_str().unwrap();
            let layout = ExactLayout::derive_record(pin,&d,profile(),options("{}"),|_| None)?;
            assert_eq!(layout.geometry().field_offsets,vec![0,8]);
            assert_eq!((layout.geometry().size,layout.geometry().alignment),(16,8));
            if kind.ends_with("Word") {
                assert!(d.record_members().is_err());
                assert!(crate::c_scalar_type(kind).is_none());
                let detached = TargetAbiProfile::for_word_target(("i686","linux"))?;
                // Scalar metadata alone cannot authorize a cross-target aggregate.
                assert!(ExactLayout::derive_record(pin,&d,detached,options("{}"),|_|None).is_err());
            }
        }
        Ok(())
    }

    #[test]
    fn darwin_arm64_geometry_and_profile_identity() -> Result<()> {
        let mac = TargetAbiProfile::for_native_target(("aarch64", "macos"))?;
        let kinds = ["Bool", "I8", "U8", "I16", "U16", "I32", "U32", "F32", "I64", "U64", "F64", "U8"];
        let record = declaration("Values", kinds.iter().enumerate()
            .map(|(i, k)| scalar(&format!("f{i}"), k)).collect());
        let derive = |abi| ExactLayout::derive_record(INNER, &record, abi, options("{}"), |_| None);
        let layout = derive(mac.clone())?;
        let g = layout.geometry();
        assert_eq!(g.field_offsets, [0, 1, 2, 4, 6, 8, 12, 16, 24, 32, 40, 48]);
        assert_eq!((g.size, g.alignment, g.array_stride, g.trailing_padding), (56, 8, 56, 7));
        let linux = derive(profile())?;
        assert_ne!(layout.layout_hash(), linux.layout_hash());
        assert_ne!(layout.type_hash()?, linux.type_hash()?);
        assert!(derive(TargetAbiProfile { version: 2, ..mac.clone() }).is_err());

        let mut outer = declaration("Outer", vec![scalar("flag", "U8")]);
        outer.parents.push(Parent { name: "base".into(), struct_impl_hash: INNER.into() });
        let parent = |selected: &ExactLayout| {
            let fields = serde_json::from_value(json!({"base": {"layout_hash": selected.layout_hash()}})).unwrap();
            ExactLayout::derive_record(OUTER, &outer, mac.clone(), fields, |_| Some(selected))
        };
        assert_eq!(parent(&layout)?.geometry().field_offsets, [0, 56]);
        assert!(parent(&linux).is_err());
        Ok(())
    }

    #[test]
    fn exact_layout_normalizes_host_and_retains_fixed_orders() {
        let record = declaration(
            "Socket",
            vec![
                scalar("flag", "U8"),
                scalar("port", "U16"),
                scalar("id", "U32"),
            ],
        );
        let layout = |source| {
            ExactLayout::derive_record(INNER, &record, profile(), options(source), |_| None)
                .unwrap()
        };

        let host = layout("{}");
        assert_eq!(
            host,
            layout(r#"{"flag":{},"id":{},"port":{"byte_order":"host"}}"#)
        );
        assert_eq!(host.geometry().field_offsets, [0, 2, 4]);
        assert_eq!(host.geometry().size, 8);
        assert_eq!(host.geometry().alignment, 4);
        assert_eq!(host.geometry().internal_padding[0].offset, 1);
        assert_eq!(host.geometry().internal_padding[0].size, 1);

        let network = layout(r#"{"port":{"byte_order":"net"},"id":{"byte_order":"le"}}"#);
        assert_eq!(
            network,
            layout(r#"{"id":{"byte_order":"le"},"port":{"byte_order":"net"}}"#)
        );
        let big = layout(r#"{"port":{"byte_order":"be"},"id":{"byte_order":"le"}}"#);
        assert_eq!(network.geometry(), big.geometry());
        assert_ne!(network.layout_hash(), big.layout_hash());
        assert_ne!(network.type_hash().unwrap(), big.type_hash().unwrap());
        assert_ne!(network.type_hash().unwrap(), host.type_hash().unwrap());
    }

    #[test]
    fn exact_layout_rejects_bad_options_before_normalization() {
        for source in [
            r#"{"port":{},"port":{}}"#,
            r#"{"port":{"byte_order":"host","byte_order":"le"}}"#,
            r#"{"port":{"endianness":"be"}}"#,
            r#"{"port":{"byte_order":null}}"#,
        ] {
            assert!(
                serde_json::from_str::<FieldLayouts>(source).is_err(),
                "{source}"
            );
        }

        let record = declaration("Socket", vec![scalar("flag", "U8"), scalar("port", "U16")]);
        let check = |source| {
            ExactLayout::derive_record(INNER, &record, profile(), options(source), |_| None)
        };
        for (source, message) in [
            (r#"{"unknown":{}}"#, "unknown structure layout field"),
            (
                r#"{"flag":{"byte_order":"host"}}"#,
                "does not support a byte order",
            ),
            (
                r#"{"port":{"layout_hash":"none"}}"#,
                "cannot select a nested layout",
            ),
        ] {
            let error = check(source).unwrap_err();
            assert!(error.to_string().contains(message), "{error}");
        }
    }

    #[test]
    fn exact_closure_reports_nested_conflict_and_ignores_catalog_rows() {
        let inner = declaration("Inner", vec![scalar("value", "U16")]);
        let first =
            ExactLayout::derive_record(INNER, &inner, profile(), options("{}"), |_| None).unwrap();
        let second = ExactLayout::derive_record(
            INNER,
            &inner,
            profile(),
            options(r#"{"value":{"byte_order":"net"}}"#),
            |_| None,
        )
        .unwrap();
        let mut outer = declaration("Outer", vec![scalar("suffix", "U8")]);
        outer.parents.push(Parent {
            name: "parent".into(),
            struct_impl_hash: INNER.into(),
        });
        let derive_outer = |selected: &ExactLayout| {
            let nested =
                serde_json::from_value(json!({"parent": {"layout_hash": selected.layout_hash()}}))
                    .unwrap();
            ExactLayout::derive_record(OUTER, &outer, profile(), nested, |_| Some(selected))
        };
        let through_first = derive_outer(&first).unwrap();
        let through_second = derive_outer(&second).unwrap();
        assert_eq!(through_first.geometry().field_offsets, [0, 2]);
        assert_eq!(through_first.geometry(), through_second.geometry());
        assert_ne!(
            through_first.type_hash().unwrap(),
            through_second.type_hash().unwrap()
        );

        let unrelated =
            ExactLayout::derive_record(OTHER, &inner, profile(), options("{}"), |_| None).unwrap();
        assert!(derive_outer(&unrelated)
            .unwrap_err()
            .to_string()
            .contains("does not match declaration"));
        assert!(
            ExactLayout::derive_record(OUTER, &outer, profile(), options("{}"), |_| None)
                .unwrap_err()
                .to_string()
                .contains("requires an exact nested layout")
        );

        let layouts = [&first, &second, &through_first, &through_second, &unrelated];
        let resolve = |hash: &str| {
            layouts
                .iter()
                .copied()
                .find(|row| row.layout_hash() == hash)
        };
        check_layout_closure(
            [
                (first.layout_hash(), "entry -> direct".into()),
                (
                    through_first.layout_hash(),
                    "entry -> facade -> provider".into(),
                ),
            ],
            resolve,
        )
        .unwrap();
        check_layout_closure([(through_second.layout_hash(), "entry".into())], resolve).unwrap();

        let error = check_layout_closure(
            [
                (first.layout_hash(), "entry -> direct".into()),
                (
                    through_second.layout_hash(),
                    "entry -> facade -> provider".into(),
                ),
            ],
            resolve,
        )
        .unwrap_err()
        .to_string();
        for expected in [
            first.layout_hash(),
            second.layout_hash(),
            "entry -> direct",
            "entry -> facade -> provider -> parent",
        ] {
            assert!(error.contains(expected), "{error}");
        }
    }
}

#[cfg(test)]
pub(crate) mod fixed_array_layout_tests {
    use super::*;

    #[test]
    fn fixed_array_layout_matches_native_stride_and_refuses_c_signatures() -> Result<()> {
        let declaration: Declaration = serde_json::from_value(json!({
            "name":"syscalls.StatCandidate","parents":[],"copy_policy":"copyable",
            "fields":[
                {"name":"mode","type":"U32"},
                {"name":"unused","type":{"fixed_array":{"element":"I64","length":3}}},
                {"name":"end","type":"U16"}
            ]
        }))?;
        for (element, length, expected) in [("Bool", 3, (3, 1)), ("F64", 2, (16, 8))] {
            let array = crate::structure::FixedScalarArray { element: element.into(), length };
            assert_eq!(array.c_geometry()?, expected);
        }
        let row = exact_declaration_row(&declaration, |_| unreachable!())?;
        let pin = row["struct_impl_hash"].as_str().unwrap();
        let abi = TargetAbiProfile { abi: LINUX_X86_64_C_ABI.into(), version: 1 };
        let mac = TargetAbiProfile::for_native_target(("aarch64", "macos"))?;
        assert!(ExactLayout::derive_record(pin, &declaration, mac, FieldLayouts::default(), |_| None).is_err());
        let layout = ExactLayout::derive_record(pin, &declaration, abi.clone(), FieldLayouts::default(), |_| None)?;
        assert_eq!(layout.geometry().field_offsets, [0, 8, 32]);
        assert_eq!((layout.geometry().size, layout.geometry().alignment, layout.geometry().array_stride), (40, 8, 40));

        let mut changed = serde_json::to_value(&declaration)?;
        changed["fields"][1]["type"]["fixed_array"]["length"] = json!(4);
        let changed: Declaration = serde_json::from_value(changed)?;
        let new_row = exact_declaration_row(&changed, |_| unreachable!())?;
        assert_ne!(row["identity_hash"], new_row["identity_hash"]);
        assert_ne!(row["struct_impl_hash"], new_row["struct_impl_hash"]);
        let reordered = ExactLayout::derive_record(pin, &declaration, abi, serde_json::from_value(json!({
            "unused":{"byte_order":"le"}
        }))?, |_| None);
        assert!(reordered.is_err());

        let tables = BTreeMap::from([
            ("structures".into(), BTreeMap::from([(pin.into(), row.clone())])),
            ("structure_types".into(), BTreeMap::new()),
            ("structure_bindings".into(), BTreeMap::new()),
        ]);
        let layouts = BTreeMap::from([(layout.layout_hash().into(), layout)]);
        match crate::abi_contract::admitted_foreign_layouts(&tables, &layouts, LINUX_X86_64_C_ABI, [pin].into_iter()) {
            Err(error) => assert!(error.to_string().contains("fixed array fields are unsupported at C call boundaries")),
            Ok(_) => panic!("fixed array in a native C signature was accepted"),
        }
        Ok(())
    }

    /// Construct the exact UAPI-shaped unbound rows used by staging controls.
    pub(crate) fn linux_stat_layout_candidate() -> Result<(Tables, String)> {
        let mut fields: Vec<Value> = [
            ("st_dev", "U64"), ("st_ino", "U64"), ("st_nlink", "U64"),
            ("st_mode", "U32"), ("st_uid", "U32"), ("st_gid", "U32"), ("__pad0", "U32"),
            ("st_rdev", "U64"), ("st_size", "I64"), ("st_blksize", "I64"), ("st_blocks", "I64"),
            ("st_atime", "U64"), ("st_atime_nsec", "U64"), ("st_mtime", "U64"),
            ("st_mtime_nsec", "U64"), ("st_ctime", "U64"), ("st_ctime_nsec", "U64"),
        ].into_iter().map(|(name, kind)| json!({"name": name, "type": kind})).collect();
        fields.push(json!({"name":"__unused","type":{"fixed_array":{"element":"I64","length":3}}}));
        let declaration: Declaration = serde_json::from_value(json!({
            "name":"syscalls.Stat","parents":[],"copy_policy":"copyable","fields":fields,
        }))?;
        let row = exact_declaration_row(&declaration, |_| unreachable!())?;
        let pin = row["struct_impl_hash"].as_str().unwrap().to_owned();
        let abi = TargetAbiProfile { abi: LINUX_X86_64_C_ABI.into(), version: 1 };
        let layout = ExactLayout::derive_record(&pin, &declaration, abi.clone(), FieldLayouts::default(), |_| None)?;
        let layout_hash = layout.layout_hash().to_owned();
        let type_hash = layout.type_hash()?;
        let geometry = layout.geometry();
        assert_eq!(geometry.field_offsets, [
            0, 8, 16, 24, 28, 32, 36, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112, 120,
        ]);
        assert_eq!((geometry.size, geometry.alignment, geometry.array_stride), (144, 8, 144));
        let mut tables: Tables = ["structures", "contracts", "constants", "structure_layouts",
            "structure_types", "structure_bindings", "versions",
        ].into_iter().map(|name| (name.into(), BTreeMap::new())).collect();
        tables.get_mut("structures").unwrap().insert(pin, row);
        tables.get_mut("structure_layouts").unwrap().insert(layout_hash.clone(), serde_json::to_value(layout)?);
        tables.get_mut("structure_types").unwrap().insert(type_hash.clone(), json!({
            "type_hash":type_hash,"layout_hash":layout_hash,
        }));
        Ok((tables, type_hash))
    }

    #[test]
    fn linux_stat_exact_shape_stages_but_cannot_bind() -> Result<()> {
        let (mut tables, type_hash) = linux_stat_layout_candidate()?;
        let abi = TargetAbiProfile { abi: LINUX_X86_64_C_ABI.into(), version: 1 };
        assert_eq!(admit_unified_structure_rows(&tables)?.len(), 1);
        assert!(admit_exact_structure_rows(&tables).is_err());
        let version = "01".repeat(32);
        tables.get_mut("versions").unwrap().insert(version.clone(), json!({}));
        tables.get_mut("structure_bindings").unwrap().insert(abi.binding_key(&version, "syscalls.Stat")?, json!({
            "version_hash":version,"structure_name":"syscalls.Stat","type_hash":type_hash,"target_abi_profile":abi,
        }));
        let error = admit_unified_structure_rows(&tables).unwrap_err();
        assert!(error.to_string().contains("exact structure selection with a fixed array is unsupported"));
        Ok(())
    }
}
