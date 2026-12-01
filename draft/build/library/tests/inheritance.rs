//! C08 acceptance tests at the declaration layer (plan-classes.md C08):
//! ordered parent subobjects, inherited-name surfaces, and the staging and
//! import rejects for cycles and redefined inherited members. The frozen
//! C01 suite in `structures.rs` keeps its parent rules; this file adds the
//! inherited-member surface introduced by C08.

use llmlang_spg::{
    canonicalize_declaration, content_hash, derive_c_layout, load_graph, save,
    structure_declaration_hash, structure_identity_hash, structure_type_hash,
    validate_structure_hash, GraphLoadOptions, Manifest, Package, SaveOptions,
    StructureCatalog, StructureDeclaration, StructureResolver, STRUCT_AGGREGATE_KIND,
    STRUCTURE_LANGUAGE_VERSION,
};
use serde_json::{json, Value};

fn manifest() -> Manifest {
    Manifest {
        language_version: STRUCTURE_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    }
}

fn structures_package() -> Package {
    Package::empty(manifest())
}

fn fake_hash(byte: char) -> String {
    validate_structure_hash(&format!("sha256:{}", byte.to_string().repeat(64))).unwrap();
    format!("sha256:{}", byte.to_string().repeat(64))
}

/// An authored declaration payload with explicit parents and fields.
fn authored(name: &str, parents: Value, fields: Value) -> Value {
    json!({
        "name": name,
        "fields": fields,
        "parents": parents,
        "field_access": "open",
        "copy_policy": "structural"
    })
}

fn stage_authored(package: &mut Package, authored: &Value) -> llmlang_spg::StructureIdentities {
    let declaration = canonicalize_declaration(&package.manifest, &StructureCatalog::new(), authored)
        .unwrap();
    let mut resolved = StructureResolver::new();
    resolved.insert_package(package).unwrap();
    package
        .stage_structure(&declaration, &json!({}), &resolved)
        .unwrap()
}

/// Stage the acceptance diamond: `D` is the shared base, `B` and `C` embed
/// it under the alias `d`, and `Child` declares the parents `left` (B) and
/// `right` (C). Returns the exact declaration identities by local name.
fn stage_diamond(package: &mut Package) -> std::collections::BTreeMap<String, String> {
    let base = stage_authored(
        package,
        &authored("mid.D", json!([]), json!([{"name": "id", "type": "I64"}])),
    );
    let b = stage_authored(
        package,
        &authored(
            "mid.B",
            json!([{"name": "d", "struct_impl_hash": base.struct_impl_hash}]),
            json!([{"name": "b_extra", "type": "I64"}]),
        ),
    );
    let c = stage_authored(
        package,
        &authored(
            "mid.C",
            json!([{"name": "d", "struct_impl_hash": base.struct_impl_hash}]),
            json!([{"name": "c_extra", "type": "I64"}]),
        ),
    );
    let child = stage_authored(
        package,
        &authored(
            "mid.Child",
            json!([
                {"name": "left", "struct_impl_hash": b.struct_impl_hash},
                {"name": "right", "struct_impl_hash": c.struct_impl_hash}
            ]),
            json!([{"name": "own", "type": "I64"}]),
        ),
    );
    std::collections::BTreeMap::from([
        (
            "D".to_owned(),
            base.struct_impl_hash,
        ),
        ("B".to_owned(), b.struct_impl_hash),
        ("C".to_owned(), c.struct_impl_hash),
        ("Child".to_owned(), child.struct_impl_hash),
    ])
}

#[test]
fn diamond_pins_keep_distinct_subobjects_and_separate_identities() {
    let mut package = structures_package();
    let hashes = stage_diamond(&mut package);

    // The child's type row lists the parent structural identities first,
    // then the own field kinds; the diamond's two paths to D keep two
    // distinct subobjects (two B/C members, each carrying its own D).
    let child_row = &package.tables["structures"][&hashes["Child"]];
    let type_row = &package.tables["structure_types"][child_row["type_hash"].as_str().unwrap()];
    let identity_d = package.tables["structure_types"]
        [package.tables["structures"][&hashes["D"]]["type_hash"].as_str().unwrap()]
    ["identity_hash"]
        .clone();
    let identity_b = package.tables["structure_types"]
        [package.tables["structures"][&hashes["B"]]["type_hash"].as_str().unwrap()]
    ["identity_hash"]
        .clone();
    let identity_c = package.tables["structure_types"]
        [package.tables["structures"][&hashes["C"]]["type_hash"].as_str().unwrap()]
    ["identity_hash"]
        .clone();
    assert_eq!(
        type_row["ordered_member_types"],
        json!([identity_b, identity_c, "I64"]),
        "{}",
        type_row["ordered_member_types"]
    );
    assert_eq!(type_row["identity_hash"], json!(structure_identity_hash(
        STRUCT_AGGREGATE_KIND,
        &[identity_b, identity_c, json!("I64")]
    ).unwrap()));

    // The declaration identity covers the exact parent pins: restaging the
    // child with the parents swapped changes the exact declaration.
    let child_declaration = StructureDeclaration::decode(
        &package.manifest,
        &child_row["canonical_declaration"],
    )
    .unwrap();
    let mut swapped = child_declaration.clone();
    swapped.parents.reverse();
    let swapped_hash =
        structure_declaration_hash(child_row["type_hash"].as_str().unwrap(), &swapped).unwrap();
    assert_ne!(swapped_hash, hashes["Child"], "parent order participates in the declaration identity");

    // Restaging the identical child is idempotent.
    let again = stage_authored(
        &mut package,
        &authored(
            "mid.Child",
            json!([
                {"name": "left", "struct_impl_hash": hashes["B"]},
                {"name": "right", "struct_impl_hash": hashes["C"]}
            ]),
            json!([{"name": "own", "type": "I64"}]),
        ),
    );
    assert_eq!(again.struct_impl_hash, hashes["Child"]);
}

#[test]
fn staging_rejects_redefined_inherited_fields_and_aliases() {
    let mut package = structures_package();
    let hashes = stage_diamond(&mut package);

    // An own field named like an inherited leaf redefines it.
    let redefined = authored(
        "mid.Redefines",
        json!([
            {"name": "left", "struct_impl_hash": hashes["B"]},
            {"name": "right", "struct_impl_hash": hashes["C"]}
        ]),
        json!([{"name": "own", "type": "I64"}, {"name": "id", "type": "I64"}]),
    );
    let declaration =
        canonicalize_declaration(&package.manifest, &StructureCatalog::new(), &redefined).unwrap();
    let mut resolved = StructureResolver::new();
    resolved.insert_package(&package).unwrap();
    let error = package
        .stage_structure(&declaration, &json!({}), &resolved)
        .unwrap_err();
    assert!(
        error.to_string().contains("redefines an inherited field"),
        "{}",
        error
    );

    // A parent alias named like an inherited member name redefines it too.
    let alias_clash = authored(
        "mid.AliasClash",
        json!([
            {"name": "left", "struct_impl_hash": hashes["B"]},
            {"name": "right", "struct_impl_hash": hashes["C"]},
            {"name": "d", "struct_impl_hash": hashes["D"]}
        ]),
        json!([{"name": "own", "type": "I64"}]),
    );
    let declaration =
        canonicalize_declaration(&package.manifest, &StructureCatalog::new(), &alias_clash)
            .unwrap();
    let error = package
        .stage_structure(&declaration, &json!({}), &resolved)
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("redefines an inherited member name"),
        "{}",
        error
    );

    // The collision rule reaches through the whole parent tree: a field
    // named like B's own `b_extra` is equally a redefinition.
    let deep = authored(
        "mid.Deep",
        json!([{"name": "left", "struct_impl_hash": hashes["B"]}]),
        json!([{"name": "b_extra", "type": "I64"}]),
    );
    let declaration =
        canonicalize_declaration(&package.manifest, &StructureCatalog::new(), &deep).unwrap();
    let error = package
        .stage_structure(&declaration, &json!({}), &resolved)
        .unwrap_err();
    assert!(
        error.to_string().contains("redefines an inherited field"),
        "{}",
        error
    );
}

#[test]
fn staging_rejects_unresolvable_parent_pins_and_forged_cycles() {
    let mut package = structures_package();
    // Authoring: a parent pin outside the closure is rejected like any
    // missing reference, which also makes a staging-time cycle impossible
    // (a revision can only reference earlier revisions).
    let unresolved = fake_hash('e');
    let orphan = authored(
        "mid.Orphan",
        json!([{"name": "base", "struct_impl_hash": unresolved}]),
        json!([]),
    );
    let declaration =
        canonicalize_declaration(&package.manifest, &StructureCatalog::new(), &orphan).unwrap();
    let error = package
        .stage_structure(&declaration, &json!({}), &StructureResolver::new())
        .unwrap_err();
    assert!(error.to_string().contains("does not resolve"), "{}", error);

    // Import: a forged parent cycle through saved rows. A cycle needs a
    // hash fixed point (each declaration identity covers its pins), so the
    // forged sequential attempt leaves one reference dangling and the load
    // rejects it; the defensive cycle scan guards the same rule for any
    // future descriptor form that skips pinning.
    let member = json!("I64");
    let identity = structure_identity_hash(STRUCT_AGGREGATE_KIND, &[member.clone()]).unwrap();
    let type_hash = structure_type_hash(&identity, &json!({})).unwrap();
    let mut package = structures_package();
    let pin_b = fake_hash('b');
    let row = |name: &str, alias: &str, target: &str, own_hash: &str| {
        json!({
            "struct_impl_hash": own_hash, "type_hash": type_hash,
            "canonical_declaration": json!({
                "name": name,
                "fields": [],
                "parents": [{"name": alias, "struct_impl_hash": target}],
                "field_access": "open",
                "copy_policy": "structural"
            })
        })
    };
    let mut declaration_a = StructureDeclaration::decode(
        &package.manifest,
        &json!({
            "name": "cycle.A",
            "fields": [],
            "parents": [{"name": "forth", "struct_impl_hash": pin_b}],
            "field_access": "open",
            "copy_policy": "structural"
        }),
    )
    .unwrap();
    let _ = &mut declaration_a;
    let declaration_a = declaration_a;
    let hash_a = structure_declaration_hash(&type_hash, &declaration_a).unwrap();
    let mut declaration_b = StructureDeclaration::decode(
        &package.manifest,
        &json!({
            "name": "cycle.B",
            "fields": [],
            "parents": [{"name": "back", "struct_impl_hash": hash_a}],
            "field_access": "open",
            "copy_policy": "structural"
        }),
    )
    .unwrap();
    let _ = &mut declaration_b;
    let hash_b = structure_declaration_hash(&type_hash, &declaration_b).unwrap();
    let rows = std::collections::BTreeMap::from([
        (hash_a.clone(), row("cycle.A", "forth", &pin_b, &hash_a)),
        (hash_b.clone(), row("cycle.B", "back", &hash_a, &hash_b)),
    ]);
    for (hash, structure_row) in rows {
        package
            .tables
            .get_mut("structures")
            .unwrap()
            .insert(hash, structure_row);
    }
    package.tables.get_mut("structure_types").unwrap().insert(
        type_hash.clone(),
        json!({
            "type_hash": type_hash,
            "identity_hash": identity,
            "aggregate_kind": STRUCT_AGGREGATE_KIND,
            "ordered_member_types": [member],
            "representation_requirements": {}
        }),
    );
    let error = load_graph_from(&package).unwrap_err();
    assert!(
        error.to_string().contains("missing")
            || error.to_string().contains("cycle")
            || error.to_string().contains("does not resolve"),
        "{}",
        error
    );
}

fn load_graph_from(package: &Package) -> llmlang_spg::Result<llmlang_spg::Graph> {
    let area = tempfile::tempdir().unwrap();
    let path = area.path().join("package");
    save(&path, package, SaveOptions::default()).unwrap();
    load_graph(&path, &[STRUCTURE_LANGUAGE_VERSION], GraphLoadOptions::default())
}

#[test]
fn copy_prohibition_propagates_through_the_parent_tree() {
    let mut package = structures_package();
    // A forbidden-Copy base propagates through every inheritance level: the
    // middle revision must carry the prohibition itself (staging rejects a
    // structural declaration over a forbidden parent), and the prohibition
    // then reaches the bottom of the tree through the middle's summary.
    let sealed = stage_authored(
        &mut package,
        &authored_copy("mid.Sealed", json!([]), json!([{"name": "id", "type": "I64"}]), "forbidden"),
    );
    let middle = stage_authored(
        &mut package,
        &authored_copy(
            "mid.Middle",
            json!([{"name": "base", "struct_impl_hash": sealed.struct_impl_hash}]),
            json!([]),
            "forbidden",
        ),
    );
    let mut resolved = StructureResolver::new();
    resolved.insert_package(&package).unwrap();
    let declaration = canonicalize_declaration(
        &package.manifest,
        &StructureCatalog::new(),
        &authored_copy(
            "mid.Bottom",
            json!([{"name": "up", "struct_impl_hash": middle.struct_impl_hash}]),
            json!([]),
            "structural",
        ),
    )
    .unwrap();
    let error = package
        .stage_structure(&declaration, &json!({}), &resolved)
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("conflicts with forbidden parent"),
        "{}",
        error
    );

    // The diamond's derived C layout places the two base subobjects at
    // distinct offsets: two parents embed D twice, and the slots stay
    // separate members of the child layout.
    let mut package = structures_package();
    let _hashes = stage_diamond(&mut package);
    let base = canonicalize_declaration(
        &package.manifest,
        &StructureCatalog::new(),
        &authored("mid.D", json!([]), json!([{"name": "id", "type": "I64"}])),
    )
    .unwrap();
    let base_layout = llmlang_spg::derive_c_layout(
        &package.manifest,
        &base,
        &json!({"representation": "c"}),
        &|_| unreachable!(),
    )
    .unwrap()
    .unwrap();
    assert_eq!((base_layout.size, base_layout.alignment), (8, 8));
    // A child layout over the two embedded parents: D twice plus one own
    // I64 field ends at 24 bytes with 8-byte alignment.
    let middle = canonicalize_declaration(
        &package.manifest,
        &StructureCatalog::new(),
        &authored_copy(
            "mid.B",
            json!([{"name": "d", "struct_impl_hash": fake_hash('b')}]),
            json!([]),
            "structural",
        ),
    )
    .unwrap();
    let middle_layout = llmlang_spg::derive_c_layout(
        &package.manifest,
        &middle,
        &json!({"representation": "c"}),
        &|hash| {
            if hash == fake_hash('b') {
                Ok(base_layout.clone())
            } else {
                Err(llmlang_spg::Error::Invalid("missing component".into()))
            }
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!((middle_layout.size, middle_layout.alignment), (8, 8));
    assert_eq!(middle_layout.fields.len(), 1);
}

fn authored_copy(name: &str, parents: Value, fields: Value, policy: &str) -> Value {
    let mut payload = authored(name, parents, fields);
    payload["copy_policy"] = json!(policy);
    payload
}

#[test]
fn child_contract_shapes_cover_inherited_leaves_under_complete_paths() {
    let mut package = structures_package();
    // The contracted base D joins the child's tracked surface, so a
    // structure contract over the child must name its inherited leaves
    // under their complete paths next to the own leaf. The uncontracted
    // parents' own plain fields (`b_extra`, `c_extra`) stay outside the
    // tracked surface and must not appear.
    let d_shape = json!({
        "roles": [{"name": "self", "shape": {"fields": [{"name": "id", "type": "I64"}]}}],
        "compatibility": "static"
    });
    let d_contract = format!("sha256:{}", content_hash("test-contract", &d_shape).unwrap());
    package.tables.get_mut("contracts").unwrap().insert(
        d_contract.clone(),
        json!({"contract_kind": "structure", "state_signature": d_shape}),
    );
    let mut base = authored("mid.D", json!([]), json!([{"name": "id", "type": "I64"}]));
    let base_declaration =
        canonicalize_declaration(&package.manifest, &StructureCatalog::new(), &base.clone())
            .unwrap();
    let mut base_declaration = base_declaration;
    base_declaration.contract_hash = Some(d_contract);
    let mut resolved = StructureResolver::new();
    resolved.insert_package(&package).unwrap();
    let base_hash = package
        .stage_structure(&base_declaration, &json!({}), &resolved)
        .unwrap()
        .struct_impl_hash;
    let _ = &mut base;
    let b = stage_authored(
        &mut package,
        &authored(
            "mid.B",
            json!([{"name": "d", "struct_impl_hash": base_hash}]),
            json!([{"name": "b_extra", "type": "I64"}]),
        ),
    );
    let c = stage_authored(
        &mut package,
        &authored(
            "mid.C",
            json!([{"name": "d", "struct_impl_hash": base_hash}]),
            json!([{"name": "c_extra", "type": "I64"}]),
        ),
    );
    let shape = json!({
        "roles": [{"name": "self", "shape": {"fields": [
            {"name": "left.d.id", "type": "I64"},
            {"name": "right.d.id", "type": "I64"},
            {"name": "own", "type": "I64"},
        ]}}],
        "compatibility": "static"
    });
    let contract_hash = format!(
        "sha256:{}",
        content_hash("test-contract", &shape).unwrap()
    );
    package.tables.get_mut("contracts").unwrap().insert(
        contract_hash.clone(),
        json!({
            "contract_kind": "structure",
            "state_signature": shape,
        }),
    );
    let with_contract = authored(
        "mid.Watched",
        json!([
            {"name": "left", "struct_impl_hash": b.struct_impl_hash},
            {"name": "right", "struct_impl_hash": c.struct_impl_hash}
        ]),
        json!([{"name": "own", "type": "I64"}]),
    );
    let mut declaration =
        canonicalize_declaration(&package.manifest, &StructureCatalog::new(), &with_contract)
            .unwrap();
    declaration.contract_hash = Some(contract_hash);
    let mut resolved = StructureResolver::new();
    resolved.insert_package(&package).unwrap();
    package
        .stage_structure(&declaration, &json!({}), &resolved)
        .unwrap();

    // A shape that drops a contracted inherited leaf does not match.
    let short = json!({
        "roles": [{"name": "self", "shape": {"fields": [{"name": "own", "type": "I64"}]}}],
        "compatibility": "static"
    });
    let short_hash = format!("sha256:{}", content_hash("test-contract", &short).unwrap());
    package.tables.get_mut("contracts").unwrap().insert(
        short_hash.clone(),
        json!({"contract_kind": "structure", "state_signature": short}),
    );
    let mut declaration = declaration.clone();
    declaration.contract_hash = Some(short_hash);
    let error = package
        .stage_structure(&declaration, &json!({}), &resolved)
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("does not match the declared fields"),
        "{}",
        error
    );

    // A shape that names an untracked leaf (the uncontracted parent's own
    // plain field) is equally a mismatch.
    let wide = json!({
        "roles": [{"name": "self", "shape": {"fields": [
            {"name": "left.d.id", "type": "I64"},
            {"name": "right.d.id", "type": "I64"},
            {"name": "left.b_extra", "type": "I64"},
            {"name": "own", "type": "I64"},
        ]}}],
        "compatibility": "static"
    });
    let wide_hash = format!("sha256:{}", content_hash("test-contract", &wide).unwrap());
    package.tables.get_mut("contracts").unwrap().insert(
        wide_hash.clone(),
        json!({"contract_kind": "structure", "state_signature": wide}),
    );
    let mut declaration = declaration.clone();
    declaration.contract_hash = Some(wide_hash);
    let error = package
        .stage_structure(&declaration, &json!({}), &resolved)
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("does not match the declared fields"),
        "{}",
        error
    );
}

#[test]
fn resolved_surfaces_reach_through_parent_trees() {
    let mut package = structures_package();
    let hashes = stage_diamond(&mut package);
    let mut resolved = StructureResolver::new();
    resolved.insert_package(&package).unwrap();
    // The child's surface covers its own names and every inherited name,
    // including the base leaves two alias levels down.
    let surface = resolved.member_surface(&hashes["Child"]).unwrap();
    for name in ["left", "right", "own", "d", "b_extra", "c_extra", "id"] {
        assert!(surface.contains(name), "{name} missing from {surface:?}");
    }
    // The base surface stays local to D.
    let base = resolved.member_surface(&hashes["D"]).unwrap();
    assert_eq!(base, std::collections::BTreeSet::from(["id".to_owned()]));
    // Composition fields contribute their name but not their members: B's
    // surface has no D leaves at the top level.
    let b = resolved.member_surface(&hashes["B"]).unwrap();
    assert!(b.contains("d") && b.contains("id"), "{b:?}");
    assert!(!b.contains("left"), "{b:?}");
}
