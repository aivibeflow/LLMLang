//! Target layout derivation for C-compatible structure representations.
//!
//! The derivation follows [ADR-021](draft/adr/021-structures-and-data-layout.md):
//! the declaration stays representation-independent, and the physical layout is
//! derived separately for the selected target profile from the representation
//! requirements (`c`, optional power-of-two `alignment`, optional `packed`).
//! The rules reproduce the ABI of `#[repr(C)]` on the Linux x86-64 build
//! target, which matches the independently compiled C fixture used by the
//! layout acceptance tests:
//!
//! - fields occupy consecutive slots in declaration order (parents first, then
//!   own fields), each aligned to its natural alignment, or to one byte when
//!   the record is `packed`;
//! - an explicit `alignment` requirement raises the alignment of the whole
//!   record; it does not change field placement, and it cannot be combined
//!   with `packed`;
//! - the record alignment is the largest field alignment (one for a fieldless
//!   record), raised to the explicit `alignment` requirement when present;
//! - the size ends on the next multiple of the record alignment; the array
//!   stride equals the size.
//!
//! The sizes and alignments of the registered scalar kinds are pinned by this
//! module so that every derivation and every consumer agrees without running
//! a compiler. Field kinds whose Rust lowering does not match the pinned C
//! placement on this target (`F80`, the SIMD vectors) are rejected loudly
//! instead of deriving a layout that the emitted translation unit could not
//! satisfy.

use super::{invalid, validate_representation_requirements, Manifest, Result, StructureDeclaration};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// `(size, alignment)` of a registered scalar kind on the pinned C ABI profile.
/// Returns `None` for kinds whose supported lowering does not match the pinned
/// C placement (`F80`, the SIMD edition's fixed-shape vectors).
pub fn scalar_field_layout(kind: &str) -> Option<(u64, u64)> {
    match kind {
        "Bool" | "U8" | "I8" | "F8E4M3FN" | "F8E5M2" => Some((1, 1)),
        "U16" | "I16" | "F16" => Some((2, 2)),
        "U32" | "I32" | "F32" => Some((4, 4)),
        "U64" | "I64" | "F64" | "Usize" => Some((8, 8)),
        "Unit" => Some((0, 1)),
        _ => None,
    }
}

/// One resolved field placement of a derived layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldPlacement {
    /// Member name: a parent alias or an own field name.
    pub name: String,
    /// Byte offset from the start of the record.
    pub offset: u64,
}

/// A derived C layout: total size, alignment, and the ordered placements.
/// The array stride equals `size`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedLayout {
    pub size: u64,
    pub alignment: u64,
    pub fields: Vec<FieldPlacement>,
}

impl DerivedLayout {
    /// The canonical descriptor stored in a `structure_layouts` row.
    pub fn descriptor(&self) -> Value {
        json!({
            "size": self.size,
            "alignment": self.alignment,
            "stride": self.size,
            "fields": self.fields.iter()
                .map(|field| json!({"name": field.name, "offset": field.offset}))
                .collect::<Vec<_>>(),
        })
    }
}

fn align_to(offset: u64, alignment: u64) -> u64 {
    debug_assert!(alignment.is_power_of_two() || alignment == 0);
    if alignment == 0 {
        return offset;
    }
    (offset + alignment - 1) / alignment * alignment
}

/// The resolved `(size, alignment)` of one member type descriptor: a
/// registered scalar kind or an exact nested structure reference whose
/// layout is supplied by `component`.
fn member_layout(
    manifest: &Manifest,
    descriptor: &Value,
    component: &dyn Fn(&str) -> Result<DerivedLayout>,
) -> Result<(u64, u64)> {
    if descriptor.as_object().is_some_and(|fields| {
        fields.len() == 1 && fields.contains_key("struct_impl_hash")
    }) {
        let hash = descriptor["struct_impl_hash"].as_str().ok_or_else(|| {
            invalid("structure reference must carry a struct_impl_hash string")
        })?;
        super::validate_structure_hash(hash)?;
        let layout = component(hash)?;
        return Ok((layout.size, layout.alignment));
    }
    let name = descriptor.as_str().ok_or_else(|| {
        invalid("field type must be a scalar kind or an exact structure reference")
    })?;
    scalar_field_layout(name).ok_or_else(|| {
        invalid(format!(
            "field kind {name:?} is outside the supported C-layout slice in LLMLang {}",
            manifest.language_version
        ))
    })
}

/// Derive the C-compatible layout of one declaration from its representation
/// requirements. Returns `Ok(None)` for the default representation, whose
/// physical placement stays a compiler decision (ADR-021), so no descriptor is
/// claimed for it. Components (parent subobjects and nested structure fields)
/// resolve through `component`, which must already have derived their layouts.
pub fn derive_c_layout(
    manifest: &Manifest,
    declaration: &StructureDeclaration,
    representation: &Value,
    component: &dyn Fn(&str) -> Result<DerivedLayout>,
) -> Result<Option<DerivedLayout>> {
    let representation = validate_representation_requirements(representation)?;
    if representation.get("representation").and_then(Value::as_str) != Some("c") {
        return Ok(None);
    }
    let packed = representation.get("packed").and_then(Value::as_bool) == Some(true);
    let required_alignment = representation.get("alignment").and_then(Value::as_u64);
    if packed && required_alignment.is_some() {
        return Err(invalid(
            "the packed and alignment representation requirements cannot combine on the pinned target",
        ));
    }
    let mut members: Vec<(String, Value)> = Vec::new();
    let mut member_layouts = BTreeMap::new();
    for parent in &declaration.parents {
        let layout = component(&parent.struct_impl_hash)?;
        member_layouts.insert(parent.struct_impl_hash.as_str(), (layout.size, layout.alignment));
        members.push((parent.name.clone(), json!({"struct_impl_hash": parent.struct_impl_hash})));
    }
    for field in &declaration.fields {
        members.push((field.name.clone(), field.r#type.clone()));
    }
    let mut fields = Vec::new();
    let mut offset = 0;
    let mut alignment = 1;
    for (name, descriptor) in members {
        let (size, member_alignment) = member_layout(manifest, &descriptor, component)?;
        let member_alignment = if packed { 1 } else { member_alignment };
        alignment = alignment.max(member_alignment);
        offset = align_to(offset, member_alignment);
        fields.push(FieldPlacement { name, offset });
        offset += size;
    }
    if let Some(required) = required_alignment {
        alignment = alignment.max(required);
    }
    Ok(Some(DerivedLayout {
        size: align_to(offset, alignment),
        alignment,
        fields,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{canonicalize_declaration, StructureCatalog, STRUCTURE_LANGUAGE_VERSION};

    fn manifest() -> Manifest {
        Manifest {
            language_version: STRUCTURE_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        }
    }

    fn authored_declaration(manifest: &Manifest, authored: Value) -> StructureDeclaration {
        canonicalize_declaration(manifest, &StructureCatalog::new(), &authored).unwrap()
    }

    fn c(packed: bool, alignment: Option<u64>) -> Value {
        let mut requirements = json!({"representation": "c"});
        if packed {
            requirements["packed"] = json!(true);
        }
        if let Some(alignment) = alignment {
            requirements["alignment"] = json!(alignment);
        }
        requirements
    }

    #[test]
    fn scalar_kinds_match_the_pinned_profile() {
        assert_eq!(scalar_field_layout("I64"), Some((8, 8)));
        assert_eq!(scalar_field_layout("U8"), Some((1, 1)));
        assert_eq!(scalar_field_layout("Bool"), Some((1, 1)));
        assert_eq!(scalar_field_layout("F64"), Some((8, 8)));
        assert_eq!(scalar_field_layout("Unit"), Some((0, 1)));
        assert_eq!(scalar_field_layout("F80"), None);
        assert_eq!(scalar_field_layout("Vector<U8,16>"), None);
    }

    #[test]
    fn derives_internal_and_trailing_padding() {
        let m = manifest();
        let declaration = authored_declaration(&m, json!({
            "name": "geom.Padded",
            "fields": [
                {"name": "tag", "type": "U8"},
                {"name": "value", "type": "I64"},
                {"name": "tail", "type": "I16"},
                {"name": "flag", "type": "Bool"}
            ],
            "parents": [],
            "field_access": "open",
            "copy_policy": "structural"
        }));
        let layout =
            derive_c_layout(&m, &declaration, &c(false, None), &|_| unreachable!()).unwrap().unwrap();
        assert_eq!(layout.fields[0].offset, 0);
        assert_eq!(layout.fields[1].offset, 8);
        assert_eq!(layout.fields[2].offset, 16);
        assert_eq!(layout.fields[3].offset, 18);
        assert_eq!(layout.alignment, 8);
        assert_eq!(layout.size, 24);
        assert_eq!(layout.descriptor(), json!({
            "size": 24,
            "alignment": 8,
            "stride": 24,
            "fields": [
                {"name": "tag", "offset": 0},
                {"name": "value", "offset": 8},
                {"name": "tail", "offset": 16},
                {"name": "flag", "offset": 18}
            ],
        }));
    }

    #[test]
    fn derives_nested_members_parents_first() {
        let m = manifest();
        let inner = authored_declaration(&m, json!({
            "name": "geom.Inner",
            "fields": [
                {"name": "whole", "type": "I64"},
                {"name": "half", "type": "I16"}
            ],
            "parents": [],
            "field_access": "open",
            "copy_policy": "structural"
        }));
        let inner_layout =
            derive_c_layout(&m, &inner, &c(false, None), &|_| unreachable!()).unwrap().unwrap();
        // Internal padding after half raises the inner size to its alignment.
        assert_eq!((inner_layout.size, inner_layout.alignment), (16, 8));

        let inside = format!("sha256:{}", "a".repeat(64));
        let base = format!("sha256:{}", "b".repeat(64));
        let outer = authored_declaration(&m, json!({
            "name": "geom.Outer",
            "fields": [
                {"name": "flag", "type": "Bool"},
                {"name": "inside", "type": {"struct_impl_hash": inside}}
            ],
            "parents": [
                {"name": "base", "struct_impl_hash": base}
            ],
            "field_access": "open",
            "copy_policy": "structural"
        }));
        let hashes = BTreeMap::from([
            (format!("sha256:{}", "a".repeat(64)), inner_layout.clone()),
            (
                format!("sha256:{}", "b".repeat(64)),
                DerivedLayout { size: 4, alignment: 4, fields: Vec::new() },
            ),
        ]);
        let layout = derive_c_layout(&m, &outer, &c(false, None), &|hash| {
            hashes.get(hash).cloned().ok_or_else(|| invalid("missing component"))
        })
        .unwrap()
        .unwrap();
        // The parent subobject comes first, then the own fields.
        assert_eq!(layout.fields[0].name, "base");
        assert_eq!(layout.fields[0].offset, 0);
        assert_eq!(layout.fields[1].name, "flag");
        assert_eq!(layout.fields[1].offset, 4);
        assert_eq!(layout.fields[2].name, "inside");
        assert_eq!(layout.fields[2].offset, 8);
        assert_eq!((layout.size, layout.alignment), (24, 8));
    }

    #[test]
    fn packs_fields_and_raises_alignment() {
        let m = manifest();
        let declaration = authored_declaration(&m, json!({
            "name": "geom.Packed",
            "fields": [
                {"name": "a", "type": "U8"},
                {"name": "b", "type": "I32"}
            ],
            "parents": [],
            "field_access": "open",
            "copy_policy": "structural"
        }));
        let layout =
            derive_c_layout(&m, &declaration, &c(true, None), &|_| unreachable!()).unwrap().unwrap();
        assert_eq!((layout.size, layout.alignment), (5, 1));
        assert_eq!(layout.fields[1].offset, 1);

        let aligned = authored_declaration(&m, json!({
            "name": "geom.Aligned",
            "fields": [{"name": "a", "type": "U8"}],
            "parents": [],
            "field_access": "open",
            "copy_policy": "structural"
        }));
        let layout = derive_c_layout(&m, &aligned, &c(false, Some(16)), &|_| unreachable!())
            .unwrap()
            .unwrap();
        assert_eq!((layout.size, layout.alignment), (16, 16));
    }

    #[test]
    fn rejects_unsupported_combinations_and_kinds() {
        let m = manifest();
        let declaration = authored_declaration(&m, json!({
            "name": "geom.Bad",
            "fields": [{"name": "a", "type": "U8"}],
            "parents": [],
            "field_access": "open",
            "copy_policy": "structural"
        }));
        let error =
            derive_c_layout(&m, &declaration, &c(true, Some(4)), &|_| unreachable!()).unwrap_err();
        assert!(error.to_string().contains("cannot combine"), "{}", error);
        let wide = authored_declaration(&m, json!({
            "name": "geom.Wide",
            "fields": [{"name": "a", "type": "F80"}],
            "parents": [],
            "field_access": "open",
            "copy_policy": "structural"
        }));
        let error =
            derive_c_layout(&m, &wide, &c(false, None), &|_| unreachable!()).unwrap_err();
        assert!(error.to_string().contains("F80"), "{}", error);
        // The default representation claims no descriptor.
        let layout = derive_c_layout(&m, &declaration, &json!({}), &|_| unreachable!()).unwrap();
        assert!(layout.is_none());
    }
}
