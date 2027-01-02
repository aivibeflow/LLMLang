//! Resolve an interface's structure names in one selected version and ABI.
//! An implementation always has a concrete signature. Its own immutable
//! signature and the abstract declaration retain their distinct identities.

use crate::{
    invalid,
    named_function_text::record_sum::{map_type, SignatureLeaf},
    structure_layout::{exact_declaration_row, ExactLayout, TargetAbiProfile},
    FunctionSignature, Result, Tables,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const SPELLING: &str = "StructureByName<";

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
pub struct ResolvedStructure {
    pub struct_impl_hash: String,
    pub layout_hash: String,
    pub type_hash: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ResolvedSignature {
    pub signature: FunctionSignature,
    pub records: BTreeMap<String, ResolvedStructure>,
}

pub(crate) fn qualified(text: &str) -> Result<&str> {
    text.strip_prefix(SPELLING)
        .and_then(|tail| tail.strip_suffix('>'))
        .filter(|name| crate::structure::qualified_name(name))
        .ok_or_else(|| invalid("expected StructureByName<package.Name>"))
}

pub(crate) fn structure_name(kind: &Value) -> Option<&str> {
    kind.as_object()
        .filter(|fields| fields.len() == 1)?
        .get("structure_name")?
        .as_str()
        .filter(|name| crate::structure::qualified_name(name))
}

fn contains(kind: &Value) -> bool {
    match kind {
        Value::String(text) => text.contains(SPELLING),
        Value::Object(fields) => {
            fields.contains_key("structure_name") || fields.values().any(contains)
        }
        Value::Array(items) => items.iter().any(contains),
        _ => false,
    }
}

// The mixed-record grammar uses Record_<pin> inside sum spellings. A
// structured Result descriptor is a different grammar and stays structured.
fn sum(text: &str, visit: &mut impl FnMut(&str) -> Result<Option<String>>) -> Result<String> {
    map_type(
        text,
        |item| {
            Ok(match item {
                SignatureLeaf::Named(name) => match visit(name)? {
                    Some(pin) => format!("Record_{pin}"),
                    None => format!("{SPELLING}{name}>"),
                },
                SignatureLeaf::Exact(pin) => format!("Record_{pin}"),
                SignatureLeaf::Scalar(name) => name.to_owned(),
            })
        },
        |first, second| match second {
            Some((sep, next)) => format!("Result<{first}{sep}{next}>"),
            None => format!("Option<{first}>"),
        },
    )
}

/// Existing exact leaves remain graph references even beside deferred ones.
pub(crate) fn exact_sum_pins(kind: &Value) -> Result<BTreeSet<String>> {
    let mut pins = BTreeSet::new();
    if let Some(item) = kind.get("option") {
        return exact_sum_pins(item);
    }
    if let Some(items) = kind.get("result").and_then(Value::as_array) {
        for item in items {
            pins.extend(exact_sum_pins(item)?);
        }
        return Ok(pins);
    }
    let Some(text) = kind.as_str().filter(|s| {
        (s.starts_with("Option<") || s.starts_with("Result<")) && s.contains("Record_")
    }) else {
        return Ok(pins);
    };
    map_type(
        text,
        |leaf| {
            if let SignatureLeaf::Exact(pin) = leaf {
                pins.insert(pin.to_owned());
            }
            Ok(())
        },
        |_, _| (),
    )?;
    Ok(pins)
}

fn project_type(
    kind: &mut Value,
    parameter: bool,
    visit: &mut impl FnMut(&str) -> Result<Option<String>>,
) -> Result<()> {
    if !contains(kind)
        || crate::managed_read_type(kind)?.is_some()
        || crate::managed_option_type(kind)?.is_some()
    {
        return Ok(());
    }
    let bad = || invalid("invalid structure name or position in function signature");
    if let Some(text) = kind.as_str() {
        if !text.starts_with("Option<") && !text.starts_with("Result<") {
            return Err(bad());
        }
        *kind = Value::String(sum(text, visit)?);
        return Ok(());
    }
    if let Some(name) = structure_name(kind) {
        if let Some(pin) = visit(name)? {
            *kind = json!({"struct_impl_hash":pin});
        }
        return Ok(());
    }
    let fields = kind.as_object_mut().ok_or_else(bad)?;
    if fields.len() == 2
        && parameter
        && matches!(
            fields.get("borrow").and_then(Value::as_str),
            Some("shared" | "exclusive")
        )
    {
        let inner = fields
            .get_mut("type")
            .filter(|ty| ty.get("structure_name").is_some())
            .ok_or_else(bad)?;
        return project_type(inner, false, visit);
    }
    if fields.len() != 1 {
        return Err(bad());
    }
    if let Some(items) = fields.get_mut("result") {
        let parts = items
            .as_array_mut()
            .filter(|parts| parts.len() == 2)
            .ok_or_else(bad)?;
        for part in parts {
            project_type(part, false, visit)?;
        }
    } else if let Some(item) = fields.get_mut("option") {
        project_type(item, false, visit)?;
    } else {
        return Err(bad());
    }
    Ok(())
}

fn project(typed: &mut Value, mut visit: impl FnMut(&str) -> Result<Option<String>>) -> Result<()> {
    let parameters = typed
        .get_mut("parameters")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| invalid("missing parameters"))?;
    for parameter in parameters {
        let ty = parameter
            .get_mut("type")
            .ok_or_else(|| invalid("missing parameter type"))?;
        project_type(ty, true, &mut visit)?;
    }
    let result = typed
        .get_mut("result")
        .ok_or_else(|| invalid("missing function result"))?;
    project_type(result, false, &mut visit)
}

pub(crate) fn declared_names(typed: &Value) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    if contains(typed) {
        project(&mut typed.clone(), |name| {
            names.insert(name.to_owned());
            Ok(None)
        })?;
    }
    Ok(names)
}

/// Return only deferred type references. Ordinary authored Structure names
/// have already been resolved to exact pins and require no second lookup.
pub fn names(signature: &FunctionSignature) -> Result<BTreeSet<String>> {
    declared_names(&signature.typed)
}

fn project_with<T>(
    common: &FunctionSignature,
    mut lookup: impl FnMut(&str) -> Result<T>,
    declaration: impl Fn(&T) -> &str,
) -> Result<(FunctionSignature, BTreeMap<String, T>)> {
    let mut signature = common.clone();
    let mut records = BTreeMap::new();
    project(&mut signature.typed, |name| {
        let record = match records.entry(name.to_owned()) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                let record = lookup(name)?;
                crate::check_hash(declaration(&record))?;
                entry.insert(record)
            }
        };
        Ok(Some(declaration(record).to_owned()))
    })?;
    Ok((signature, records))
}

/// The supplied resolver must establish the binding, ABI and physical pins
/// in its own graph. Resolve each distinct qualified name exactly once.
pub fn resolve_with(
    common: &FunctionSignature,
    mut lookup: impl FnMut(&str) -> Result<ResolvedStructure>,
) -> Result<ResolvedSignature> {
    let (signature, records) = project_with(
        common,
        |name| {
            let record = lookup(name)?;
            crate::check_hash(&record.layout_hash)?;
            crate::check_hash(&record.type_hash)?;
            Ok(record)
        },
        |record| &record.struct_impl_hash,
    )?;
    Ok(ResolvedSignature { signature, records })
}

impl ResolvedSignature {
    fn checked(self, concrete: &FunctionSignature) -> Result<Self> {
        if self.signature != *concrete {
            return Err(invalid(
                "implementation differs from the resolved interface signature",
            ));
        }
        Ok(self)
    }
}

/// Compare the complete signature after resolving only the deferred leaves.
pub fn check_implementation_with(
    common: &FunctionSignature,
    concrete: &FunctionSignature,
    lookup: impl FnMut(&str) -> Result<ResolvedStructure>,
) -> Result<ResolvedSignature> {
    resolve_with(common, lookup)?.checked(concrete)
}

/// Check the shape of a retained interface against exact declarations
/// available in a consumer. This supplies no evidence of a target binding.
/// The supplier must separately satisfy the selected version and ABI.
pub fn check_retained_shape(
    common: &FunctionSignature,
    concrete: &FunctionSignature,
    lookup: impl FnMut(&str) -> Result<String>,
) -> Result<()> {
    require_concrete(concrete)?;
    let (expected, _) = project_with(common, lookup, String::as_str)?;
    if expected != *concrete {
        return Err(invalid(
            "retained signature disagrees with concrete declarations",
        ));
    }
    Ok(())
}

enum Selection<'a> {
    Version(Option<&'a str>),
    Linked(&'a str, &'a crate::Rows),
    Retained,
}

fn selection(
    name: &str,
    tables: &Tables,
    layouts: &BTreeMap<String, ExactLayout>,
    selection: Selection<'_>,
    profile: &TargetAbiProfile,
) -> Result<ResolvedStructure> {
    let bad = || {
        invalid(format!(
            "missing, ambiguous or inconsistent structure binding for {name} on {}",
            profile.abi
        ))
    };
    if !crate::structure::qualified_name(name)
        || TargetAbiProfile::for_native_target(crate::c_abi::import_target(&profile.abi)?)?
            != *profile
    {
        return Err(bad());
    }
    let row = |table: &str, key: &str| {
        tables
            .get(table)
            .and_then(|rows| rows.get(key))
            .ok_or_else(bad)
    };
    let abi = serde_json::to_value(profile)?;
    let bindings = match selection {
        Selection::Linked(_, rows) => rows,
        _ => tables.get("structure_bindings").ok_or_else(bad)?,
    };
    let mut candidates = bindings
        .iter()
        .filter(|(_, binding)| {
            binding["structure_name"] == name
                && binding["target_abi_profile"]["abi"] == profile.abi
                && binding["target_abi_profile"]["version"] == profile.version
                && match selection {
                    Selection::Version(Some(version)) | Selection::Linked(version, _) => {
                        binding["version_hash"] == version
                    }
                    Selection::Version(None) => binding.get("version_hash").is_none(),
                    Selection::Retained => true,
                }
        });
    let ty = if let Some((stored, binding)) = candidates.next() {
        let version = binding
            .get("version_hash")
            .map(|value| value.as_str().ok_or_else(bad))
            .transpose()?;
        if let Some(version) = version {
            crate::check_hash(version)?;
        }
        if candidates.next().is_some()
            || *stored != profile.binding_key(version.unwrap_or_default(), name)?
            || binding["target_abi_profile"] != abi
            || binding.as_object().map(|b| b.len()) != Some(if version.is_some() { 4 } else { 3 })
        {
            return Err(bad());
        }
        binding["type_hash"].as_str().ok_or_else(bad)?.to_owned()
    } else if matches!(selection, Selection::Retained) {
        let declarations = tables.get("structures").ok_or_else(bad)?;
        let mut matches = layouts.values().filter(|layout| {
            layout.target_abi_profile() == profile
                && declarations
                    .get(layout.declaration_hash())
                    .is_some_and(|row| row["canonical_declaration"]["name"] == name)
        });
        let layout = matches.next().ok_or_else(bad)?;
        if matches.next().is_some() {
            return Err(bad());
        }
        layout.type_hash()?
    } else {
        return Err(bad());
    };
    let type_row = row("structure_types", &ty)?;
    let hash = type_row["layout_hash"].as_str().ok_or_else(bad)?;
    let layout = layouts.get(hash).ok_or_else(bad)?;
    if type_row != &json!({"layout_hash":hash,"type_hash":ty})
        || layout.type_hash()? != ty
        || layout.layout_hash() != hash
        || layout.target_abi_profile() != profile
        || row("structure_layouts", hash)? != &serde_json::to_value(layout)?
    {
        return Err(bad());
    }
    let pin = layout.declaration_hash();
    crate::structure_layout::check_bound_fields(pin, |member| {
        let declaration = row("structures", member)?;
        let record: crate::structure::Declaration =
            serde_json::from_value(declaration["canonical_declaration"].clone())?;
        if (member == pin && record.name != name)
            || declaration["struct_impl_hash"] != member
            || exact_declaration_row(&record, |nested| {
                let id = row("structures", nested)?["identity_hash"]
                    .as_str()
                    .ok_or_else(bad)?;
                crate::check_hash(id)?;
                Ok(id.into())
            })? != *declaration
        {
            return Err(bad());
        }
        Ok(std::borrow::Cow::Owned(record))
    })?;
    Ok(ResolvedStructure {
        struct_impl_hash: pin.into(),
        layout_hash: hash.into(),
        type_hash: ty,
    })
}

impl crate::Package {
    /// Keep a supplier's exact selection apart from the importer's roots
    /// when linking already admitted packages. A linked view is transient.
    pub fn link_structure_bindings(
        &mut self,
        owner: &str,
        version: &str,
        bindings: &crate::Rows,
    ) -> Result<()> {
        crate::check_hash(version)?;
        if !self.is_unified_profile()
            || self.linked_structure_bindings.contains_key(owner)
            || bindings.values().any(|row| row["version_hash"] != version)
        {
            return Err(invalid("inconsistent linked structure selection"));
        }
        self.linked_structure_bindings
            .insert(owner.to_owned(), (version.to_owned(), bindings.clone()));
        Ok(())
    }

    /// Before linking, resolve against the consumer's retained rows alone.
    /// After linking, unselected declarations of the same name and ABI can
    /// coexist. Only the supplying version's explicit selection applies.
    pub fn imported_structure(
        &self,
        owner: &str,
        name: &str,
        layouts: &BTreeMap<String, ExactLayout>,
        profile: &TargetAbiProfile,
    ) -> Result<ResolvedStructure> {
        let source = match self.linked_structure_bindings.get(owner) {
            Some((version, bindings)) => Selection::Linked(version, bindings),
            None => Selection::Retained,
        };
        selection(name, &self.tables, layouts, source, profile)
    }
}

/// Resolve the physical pins of a foreign prototype in a consumer. If no
/// binding exists, exactly one admitted declaration and layout must match.
/// This is never used for the supplier, which requires an explicit binding.
pub fn retained_structure(
    name: &str,
    tables: &Tables,
    layouts: &BTreeMap<String, ExactLayout>,
    profile: &TargetAbiProfile,
) -> Result<ResolvedStructure> {
    selection(name, tables, layouts, Selection::Retained, profile)
}

/// Resolve in previously admitted exact layouts. None selects only staging
/// rows without a version field. Published bindings require their full key.
pub fn resolve(
    common: &FunctionSignature,
    tables: &Tables,
    layouts: &BTreeMap<String, ExactLayout>,
    version_hash: Option<&str>,
    profile: &TargetAbiProfile,
) -> Result<ResolvedSignature> {
    resolve_with(common, |name| {
        selection(
            name,
            tables,
            layouts,
            Selection::Version(version_hash),
            profile,
        )
    })
}

pub fn check_implementation(
    common: &FunctionSignature,
    concrete: &FunctionSignature,
    tables: &Tables,
    layouts: &BTreeMap<String, ExactLayout>,
    version_hash: Option<&str>,
    profile: &TargetAbiProfile,
) -> Result<ResolvedSignature> {
    resolve(common, tables, layouts, version_hash, profile)?.checked(concrete)
}

/// A bound structure is an interface obligation. It cannot stand in for a
/// concrete type in an implementation, including one with the same hash.
pub fn require_concrete(signature: &FunctionSignature) -> Result<()> {
    if !names(signature)?.is_empty() {
        return Err(invalid(
            "an implementation requires concrete structure pins",
        ));
    }
    Ok(())
}

/// Check a selected interface and function in the supplying publication.
/// Existing exact bindings need no layout traversal. A retained foreign
/// prototype alone does not authorize a local structure selection.
pub fn check_binding(
    package: &crate::Package,
    interface: &Value,
    function: &Value,
    version_hash: Option<&str>,
    target: (&str, &str),
) -> Result<ResolvedSignature> {
    let concrete = package.function_signature(function)?;
    require_concrete(&concrete)?;
    if interface["function_signature_hash"] == function["function_signature_hash"] {
        return Ok(ResolvedSignature {
            signature: concrete,
            records: BTreeMap::new(),
        });
    }
    let common = package.function_signature(interface)?;
    if !package.is_unified_profile() || names(&common)?.is_empty() {
        return Err(invalid(
            "interface and implementation signature hashes differ",
        ));
    }
    let profile = TargetAbiProfile::for_native_target(target)?;
    if !crate::target_matches(crate::target_scope(function)?, target) {
        return Err(invalid(
            "implementation does not cover the selected structure target",
        ));
    }
    let layouts = if version_hash.is_none() {
        // Versionless staging roots are checked by selection() above. The
        // enclosing VersionHash is computed only after resolving these roots.
        let mut staged = Tables::new();
        for name in [
            "structures",
            "structure_layouts",
            "structure_types",
            "contracts",
            "constants",
        ] {
            let rows = package
                .tables
                .get(name)
                .ok_or_else(|| invalid(format!("missing {name} table")))?;
            staged.insert(name.into(), rows.clone());
        }
        staged.insert("structure_bindings".into(), Default::default());
        staged.insert("versions".into(), Default::default());
        crate::structure_layout::admit_unified_structure_rows(&staged)?
    } else {
        crate::structure_layout::admit_unified_structure_rows(&package.tables)?
    };
    check_implementation(
        &common,
        &concrete,
        &package.tables,
        &layouts,
        version_hash,
        &profile,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse_authored_function_signature, parse_function_signature, Manifest, Package};

    fn manifest() -> Manifest {
        Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        }
    }

    #[test]
    fn resolves_only_type_positions_and_preserves_exact_identity() -> Result<()> {
        let text = r#"(self: {"borrow":"shared","type":"StructureByName<net.Entry>"}, v: Option<Result<StructureByName<net.Entry>,U16>>) -> {"result":["StructureByName<net.Entry>","I32"]}"#;
        let common = parse_authored_function_signature(&manifest(), text, |_| unreachable!())?;
        assert!(Package::empty(manifest())
            .stage_function_signature(&common.typed)
            .is_err());
        let canonical = crate::function_signature_text(&common.typed)?;
        assert_eq!(parse_function_signature(&manifest(), &canonical)?, common);
        assert_eq!(names(&common)?, BTreeSet::from(["net.Entry".into()]));
        let pin = "a".repeat(64);
        let concrete = parse_function_signature(
            &manifest(),
            &format!(
                r#"(self: {{"borrow":"shared","type":{{"struct_impl_hash":"{pin}"}}}}, v: Option<Result<Record_{pin},U16>>) -> {{"result":[{{"struct_impl_hash":"{pin}"}},"I32"]}}"#
            ),
        )?;
        let mut calls = 0;
        let resolved = check_implementation_with(&common, &concrete, |name| {
            assert_eq!(name, "net.Entry");
            calls += 1;
            Ok(ResolvedStructure {
                struct_impl_hash: pin.clone(),
                type_hash: "b".repeat(64),
                layout_hash: "c".repeat(64),
            })
        })?;
        assert_eq!(calls, 1);
        assert_eq!(resolved.signature, concrete);
        check_retained_shape(&common, &concrete, |_| Ok(pin.clone()))?;
        assert!(check_retained_shape(&common, &common, |_| Ok(pin.clone())).is_err());
        let mixed = format!("Result<Record_{pin}, Option<StructureByName<net.Entry>>>");
        let nested = json!({"result":[{"option":mixed},"U16"]});
        assert_eq!(exact_sum_pins(&nested)?, BTreeSet::from([pin.clone()]));
        assert_eq!(
            sum(&mixed, &mut |_| Ok(Some("e".repeat(64))))?,
            format!("Result<Record_{pin}, Option<Record_{}>>", "e".repeat(64))
        );
        assert!(crate::named_function_text::record_sum::parse_type(&json!(mixed)).is_err());
        let mut package = Package::empty(manifest()).as_unified_profile()?;
        for name in ["pkg.ReadBuffer", "pkg.ISize", "unsigned.u8"] {
            let source = format!("(v: StructureByName<{name}>) -> Option<StructureByName<{name}>>");
            let prototype =
                parse_authored_function_signature(&manifest(), &source, |_| unreachable!())?;
            package.stage_function_signature(&prototype.typed)?;
            let exact = parse_authored_function_signature(
                &manifest(),
                &format!("(v: Structure<{name}>) -> Option<Record_{pin}>"),
                |decl| {
                    assert_eq!(decl, name);
                    Ok(pin.clone())
                },
            )?;
            check_retained_shape(&prototype, &exact, |_| Ok(pin.clone()))?;
        }
        for reserved in ["ReadBuffer<n>", "ISize", "u8"] {
            let source = format!("(v: StructureByName<pkg.ReadBuffer>) -> {reserved}");
            assert!(
                parse_authored_function_signature(&manifest(), &source, |_| unreachable!())
                    .and_then(|s| package.stage_function_signature(&s.typed))
                    .is_err()
            );
        }
        let mut changed = concrete.clone();
        changed.typed["parameters"][0]["type"]["borrow"] = json!("exclusive");
        assert!(check_implementation_with(&common, &changed, |name| Ok(
            resolved.records[name].clone()
        ))
        .is_err());
        assert!(check_implementation_with(&common, &common, |name| Ok(
            resolved.records[name].clone()
        ))
        .is_err());
        for ty in [
            r#"{"structure_name":"Entry"}"#,
            r#"{"structure_name":"pkg.Entry","extra":true}"#,
            r#"{"borrow":"weak","type":{"structure_name":"pkg.Entry"}}"#,
            r#"{"other":{"structure_name":"pkg.Entry"}}"#,
            "Option<StructureByName<bad>>",
            "Vector<StructureByName<pkg.Entry>>",
        ] {
            assert!(
                parse_function_signature(&manifest(), &format!("(v: {ty}) -> Unit")).is_err(),
                "{ty}"
            );
        }
        Ok(())
    }

    #[test]
    fn rejects_other_versions_profiles_and_displaced_layouts() -> Result<()> {
        let mut package = Package::empty(manifest()).as_unified_profile()?;
        let version = "d".repeat(64);
        package
            .tables
            .get_mut("versions")
            .unwrap()
            .insert(version.clone(), json!({}));
        let name = "pkg.Cell";
        let common = parse_authored_function_signature(
            &manifest(),
            "(p: StructureByName<pkg.Cell>) -> Unit",
            |_| unreachable!(),
        )?;
        let interface =
            json!({"function_signature_hash":package.stage_function_signature(&common.typed)?});
        let mut rows = Vec::new();
        for (target, fields) in [
            (("x86_64", "linux"), json!([{"name":"tag","type":"U8"}])),
            (
                ("aarch64", "macos"),
                json!([{"name":"code","type":"I32"},{"name":"size","type":"U64"}]),
            ),
        ] {
            let profile = TargetAbiProfile::for_native_target(target)?;
            let declaration = serde_json::from_value(json!({
                "name":name,"fields":fields,"copy_policy":"copyable","parents":[]
            }))?;
            let row = exact_declaration_row(&declaration, |_| unreachable!())?;
            let pin = row["struct_impl_hash"].as_str().unwrap().to_owned();
            let layout = ExactLayout::derive_record(
                &pin,
                &declaration,
                profile.clone(),
                Default::default(),
                |_| None,
            )?;
            let ty = layout.type_hash()?;
            let key = profile.binding_key(&version, name)?;
            for (table, key, value) in [
                ("structures", pin.clone(), row),
                (
                    "structure_layouts",
                    layout.layout_hash().to_owned(),
                    serde_json::to_value(&layout)?,
                ),
                (
                    "structure_types",
                    ty.clone(),
                    json!({"type_hash":ty,"layout_hash":layout.layout_hash()}),
                ),
                (
                    "structure_bindings",
                    key.clone(),
                    json!({"structure_name":name,"version_hash":version,"target_abi_profile":profile,"type_hash":ty}),
                ),
            ] {
                package.tables.get_mut(table).unwrap().insert(key, value);
            }
            let concrete = parse_authored_function_signature(
                &manifest(),
                "(p: Structure<pkg.Cell>) -> Unit",
                |_| Ok(pin.clone()),
            )?;
            let function = json!({"impl_hash":"e".repeat(64),"arch":target.0,"os":target.1,
                "function_signature_hash":package.stage_function_signature(&concrete.typed)?});
            assert_ne!(
                function["function_signature_hash"],
                interface["function_signature_hash"]
            );
            rows.push((profile, key, ty, function, target));
        }
        let layouts = crate::structure_layout::admit_unified_structure_rows(&package.tables)?;
        for (profile, _, ty, function, target) in &rows {
            let checked = check_binding(&package, &interface, function, Some(&version), *target)?;
            assert_eq!(checked.records[name].type_hash, *ty);
            assert!(resolve(&common, &package.tables, &layouts, None, profile).is_err());
            assert!(resolve(
                &common,
                &package.tables,
                &layouts,
                Some(&"1".repeat(64)),
                profile
            )
            .is_err());
        }
        let (profile, key, ty, function, target) = &rows[0];
        // A consumer may carry both platform declarations without the supplier's roots.
        let mut consumer = package.tables.clone();
        consumer.get_mut("structure_bindings").unwrap().clear();
        let choice = retained_structure(name, &consumer, &layouts, profile)?;
        assert_eq!(choice.type_hash, *ty);
        let other = retained_structure(name, &consumer, &layouts, &rows[1].0)?;
        let pin = other.struct_impl_hash;
        let declaration =
            serde_json::from_value(consumer["structures"][&pin]["canonical_declaration"].clone())?;
        let alternate = ExactLayout::derive_record(
            &pin,
            &declaration,
            profile.clone(),
            Default::default(),
            |_| None,
        )?;
        let hash = alternate.layout_hash().to_owned();
        let alternate_type = alternate.type_hash()?;
        consumer
            .get_mut("structure_layouts")
            .unwrap()
            .insert(hash.clone(), serde_json::to_value(&alternate)?);
        consumer.get_mut("structure_types").unwrap().insert(
            alternate_type.clone(),
            json!({"type_hash":alternate_type,"layout_hash":hash}),
        );
        let alternatives = crate::structure_layout::admit_unified_structure_rows(&consumer)?;
        assert!(retained_structure(name, &consumer, &alternatives, profile).is_err());
        // Linking resolves only the supplying version and never publishes
        // the provider's bindings as the consumer's own selection.
        let mut linked = Package::with_tables(manifest(), consumer.clone()).as_unified_profile()?;
        let source = &package.tables["structure_bindings"];
        assert!(linked
            .link_structure_bindings("pkg", &"a".repeat(64), source)
            .is_err());
        linked.link_structure_bindings("pkg", &version, source)?;
        assert!(linked.tables["structure_bindings"].is_empty());
        assert_eq!(
            linked.imported_structure("pkg", name, &alternatives, profile)?,
            choice
        );
        assert!(linked
            .select_declaration_layout(&alternatives, &pin, profile)
            .is_err());
        consumer.insert(
            "structure_bindings".into(),
            package.tables["structure_bindings"].clone(),
        );
        assert_eq!(
            retained_structure(name, &consumer, &alternatives, profile)?,
            choice
        );
        consumer.get_mut("structure_types").unwrap().remove(ty);
        assert!(retained_structure(name, &consumer, &alternatives, profile).is_err());
        let mut wrong = rows[1].3.clone();
        wrong["arch"] = function["arch"].clone();
        wrong["os"] = function["os"].clone();
        assert!(check_binding(&package, &interface, &wrong, Some(&version), *target).is_err());
        let mut binding = package
            .tables
            .get_mut("structure_bindings")
            .unwrap()
            .remove(key)
            .unwrap();
        binding.as_object_mut().unwrap().remove("version_hash");
        package
            .tables
            .get_mut("structure_bindings")
            .unwrap()
            .insert(profile.binding_key("", name)?, binding);
        assert!(resolve(&common, &package.tables, &layouts, Some(&version), profile).is_err());
        assert_eq!(
            check_binding(&package, &interface, function, None, *target)?.records[name].type_hash,
            *ty
        );
        package
            .tables
            .get_mut("structure_types")
            .unwrap()
            .get_mut(ty)
            .unwrap()["layout_hash"] = json!("f".repeat(64));
        assert!(resolve(&common, &package.tables, &layouts, None, profile).is_err());
        Ok(())
    }
}
