//! Private C08 execution model for ADR-063's adopting cleanup order.
//! Exact SPG layout pins drive construction. Rust owns the initialized
//! values so the tests observe real scope exits and moves.

use llmlang_spg::structure::{Declaration, MemberType};
use llmlang_spg::structure_layout::{
    admit_exact_structure_rows, exact_declaration_row, ExactLayout, TargetAbiProfile,
};
use llmlang_spg::{language_component_registry_digest, Manifest, Package, EXACT_LAYOUTS_LANGUAGE_VERSION};
use serde_json::{json, Value};
use std::{cell::RefCell, collections::BTreeMap};

type Trace = RefCell<Vec<String>>;

enum Member<'a> {
    Tag(u16),
    Record(Owner<'a>),
}

struct Owner<'a> {
    path: String,
    cleanup: Option<fn(&mut Owner<'_>)>,
    initialized: Vec<Member<'a>>,
    trace: &'a Trace,
}

fn dispose(owner: &mut Owner<'_>) {
    for member in &owner.initialized {
        if let Member::Tag(value) = member {
            assert_eq!(*value, 7);
        }
    }
    owner.trace.borrow_mut().push(owner.path.clone());
}

impl Drop for Owner<'_> {
    fn drop(&mut self) {
        if let Some(cleanup) = self.cleanup.take() {
            cleanup(self);
        }
        while let Some(member) = self.initialized.pop() {
            if let Member::Record(record) = member {
                drop(record);
            }
        }
    }
}

fn construct<'a>(
    package: &Package,
    layouts: &BTreeMap<String, ExactLayout>,
    layout: &ExactLayout,
    trace: &'a Trace,
    path: String,
    fail_at: Option<&str>,
) -> Result<Owner<'a>, String> {
    let row = &package.tables["structures"][layout.declaration_hash()];
    let declaration: Declaration = serde_json::from_value(row["canonical_declaration"].clone()).unwrap();
    let mut owner = Owner { path, cleanup: None, initialized: Vec::new(), trace };
    let parents = declaration.parents.iter()
        .map(|parent| (parent.name.as_str(), Some(parent.struct_impl_hash.as_str())));
    let fields = declaration.fields.iter().map(|field| {
        let pin = match &field.kind {
            MemberType::Scalar(kind) if kind == "U16" => None,
            MemberType::Structure { struct_impl_hash } => Some(struct_impl_hash.as_str()),
            _ => unreachable!("the fixture uses only inline records and U16"),
        };
        (field.name.as_str(), pin)
    });
    for (name, pin) in parents.chain(fields) {
        let path = format!("{}.{name}", owner.path);
        if fail_at == Some(path.as_str()) {
            return Err(path);
        }
        let value = if let Some(pin) = pin {
            let nested = &layouts[layout.nested_layout_hash(name).unwrap()];
            assert_eq!(nested.declaration_hash(), pin);
            Member::Record(construct(package, layouts, nested, trace, path, fail_at)?)
        } else {
            Member::Tag(7)
        };
        owner.initialized.push(value);
    }
    // Arm the ordinary owner hook only after every initializer succeeds.
    owner.cleanup = declaration.cleanup.as_deref().map(|operation| {
        assert_eq!(operation, "dispose");
        dispose as fn(&mut Owner<'_>)
    });
    Ok(owner)
}

struct Fixture {
    package: Package,
    layouts: BTreeMap<String, ExactLayout>,
    root_type: String,
}

impl Fixture {
    fn new() -> Self {
        let mut package = Package::empty(Manifest {
            language_version: EXACT_LAYOUTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let mut layouts = BTreeMap::<String, ExactLayout>::new();
        let mut add = |name, parents, fields, nested: Value| {
            let declaration: Declaration = serde_json::from_value(json!({
                "name": name, "parents": parents, "fields": fields,
                "copy_policy": "forbidden", "cleanup": "dispose",
            })).unwrap();
            let row = exact_declaration_row(&declaration, |pin| {
                Ok(package.tables["structures"][pin]["identity_hash"].as_str().unwrap().into())
            }).unwrap();
            let pin = row["struct_impl_hash"].as_str().unwrap().to_owned();
            let layout = ExactLayout::derive_record(
                &pin,
                &declaration,
                TargetAbiProfile { abi: llmlang_spg::LINUX_X86_64_C_ABI.into(), version: 1 },
                serde_json::from_value(nested).unwrap(),
                |hash| layouts.get(hash),
            ).unwrap();
            let layout_hash = layout.layout_hash().to_owned();
            let type_hash = layout.type_hash().unwrap();
            for (table, key, value) in [
                ("structures", pin.clone(), row),
                ("structure_layouts", layout_hash.clone(), json!(layout)),
                ("structure_types", type_hash.clone(), json!({
                    "type_hash": type_hash, "layout_hash": layout_hash,
                })),
            ] {
                package.tables.get_mut(table).unwrap().insert(key, value);
            }
            layouts.insert(layout_hash.clone(), layout);
            (pin, layout_hash, type_hash)
        };
        let (leaf, leaf_layout, _) = add("example.Leaf", json!([]), json!([
            {"name": "tag", "type": "U16"},
        ]), json!({}));
        let (branch, branch_layout, _) = add("example.Branch", json!([]), json!([
            {"name": "early", "type": {"struct_impl_hash": leaf}},
            {"name": "tag", "type": "U16"},
        ]), json!({"early": {"layout_hash": leaf_layout}}));
        let (_, _, root_type) = add("example.Owner", json!([
            {"name": "z_parent", "struct_impl_hash": leaf},
            {"name": "a_branch", "struct_impl_hash": branch},
        ]), json!([
            {"name": "z_field", "type": {"struct_impl_hash": leaf}},
            {"name": "a_field", "type": {"struct_impl_hash": leaf}},
        ]), json!({
            "z_parent": {"layout_hash": leaf_layout},
            "a_branch": {"layout_hash": branch_layout},
            "z_field": {"layout_hash": leaf_layout},
            "a_field": {"layout_hash": leaf_layout},
        }));
        let layouts = admit_exact_structure_rows(&package.tables).unwrap();
        Self { package, layouts, root_type }
    }

    fn construct<'a>(&self, trace: &'a Trace, fail_at: Option<&str>) -> Result<Owner<'a>, String> {
        let layout_hash = self.package.tables["structure_types"][&self.root_type]["layout_hash"]
            .as_str().unwrap();
        construct(&self.package, &self.layouts, &self.layouts[layout_hash], trace, "owner".into(), fail_at)
    }
}

#[test]
fn complete_exact_owner_uses_ordinary_hook_then_reverse_fields_and_parents() {
    let fixture = Fixture::new();
    let trace = Trace::default();
    let owner = fixture.construct(&trace, None).unwrap();
    let moved = owner;
    assert!(trace.borrow().is_empty());
    drop(moved);
    assert_eq!(trace.into_inner(), [
        "owner", "owner.a_field", "owner.z_field", "owner.a_branch",
        "owner.a_branch.early", "owner.z_parent",
    ]);
}

#[test]
fn partial_exact_owner_drops_only_the_initialized_prefix() {
    let fixture = Fixture::new();
    for (failed, expected) in [
        ("owner.a_branch.tag", &["owner.a_branch.early", "owner.z_parent"][..]),
        ("owner.a_field", &[
            "owner.z_field", "owner.a_branch", "owner.a_branch.early", "owner.z_parent",
        ][..]),
    ] {
        let trace = Trace::default();
        assert_eq!(fixture.construct(&trace, Some(failed)).err().as_deref(), Some(failed));
        assert_eq!(trace.into_inner(), expected, "failed initializer {failed}");
    }
}
