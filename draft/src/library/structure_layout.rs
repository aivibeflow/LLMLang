//! Exact record layout derivation for the adopting ADR-068 profile.
//!
//! The legacy package graph does not read or write these identities.

use super::c_abi::{record_layout, RecordLayout, LINUX_X86_64_C_ABI};
use super::structure::{exact_digest, Declaration, MemberType};
use super::{c_scalar_type, invalid, Result};
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TargetAbiProfile {
    pub abi: String,
    pub version: u64,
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
        if !exact_digest(struct_impl_hash) {
            return Err(invalid(
                "exact layout requires a structure declaration digest",
            ));
        }
        if profile.abi != LINUX_X86_64_C_ABI || profile.version != 1 {
            return Err(invalid("unsupported exact layout target ABI profile"));
        }
        if declaration.variants.is_some() {
            return Err(invalid("exact record layout requires a record declaration"));
        }
        let mut options = options.0;
        let mut fields = BTreeMap::new();
        let mut dimensions = Vec::new();
        let members = declaration
            .parents
            .iter()
            .map(|parent| {
                (
                    parent.name.as_str(),
                    MemberType::Structure {
                        struct_impl_hash: parent.struct_impl_hash.clone(),
                    },
                )
            })
            .chain(
                declaration
                    .fields
                    .iter()
                    .map(|field| (field.name.as_str(), field.kind.clone())),
            );
        for (name, member) in members {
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
                    c_scalar_type(kind)
                        .map(|(_, size, alignment)| (size, alignment))
                        .ok_or_else(|| invalid(format!("unsupported exact layout scalar {kind}")))?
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
                MemberType::Constant { .. } => {
                    return Err(invalid(format!(
                        "field {name} requires an unsupported exact layout member type"
                    )));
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

    pub fn geometry(&self) -> &RecordLayout {
        &self.layout_descriptor.geometry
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
