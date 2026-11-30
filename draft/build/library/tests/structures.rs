//! C01 acceptance tests: versioned structure records, canonical structure
//! references, identities, layout separation, version bindings, and scalar
//! package compatibility.

use llmlang_spg::{
    canonicalize_declaration, canonicalize_type_descriptor, content_hash, load, load_graph,
    parse_function_signature, save, selection_digest, structure_declaration_hash,
    structure_identity_hash, structure_layout_hash, structure_reference, structure_type_hash,
    supports_structures, validate_representation_requirements, CopyPolicy, FieldAccess,
    GraphLoadOptions, LoadOptions, Manifest, Package, Relation, Row, SaveOptions,
    StructureCatalog, StructureDeclaration, StructureResolver, STRUCT_AGGREGATE_KIND,
    STRUCTURE_LANGUAGE_VERSION,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn structures_package() -> Package {
    Package::empty(Manifest {
        language_version: STRUCTURE_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
}

fn resolver_with(package: &Package) -> StructureResolver {
    let mut resolved = StructureResolver::new();
    resolved.insert_package(package).unwrap();
    resolved
}

fn fake_hash(byte: char) -> String {
    format!("sha256:{}", byte.to_string().repeat(64))
}

fn point_authored() -> Value {
    json!({
        "name": "geom.Point",
        "fields": [
            {"name": "x", "type": "I64"},
            {"name": "y", "type": "I64"}
        ],
        "parents": [],
        "field_access": "open",
        "copy_policy": "structural"
    })
}

fn stage_authored(package: &mut Package, authored: &Value) -> llmlang_spg::StructureIdentities {
    let declaration =
        canonicalize_declaration(&package.manifest, &StructureCatalog::new(), authored).unwrap();
    let resolved = resolver_with(package);
    package
        .stage_structure(&declaration, &json!({}), &resolved)
        .unwrap()
}

fn stage_point(package: &mut Package) -> llmlang_spg::StructureIdentities {
    stage_authored(package, &point_authored())
}

fn structure_contract(package: &mut Package, key: &str, declaration: &StructureDeclaration) {
    let fields: Vec<_> = declaration
        .fields
        .iter()
        .map(|field| json!({"name": field.name, "type": field.r#type}))
        .collect();
    package.tables.get_mut("contracts").unwrap().insert(
        key.into(),
        json!({
            "contract_hash": key,
            "contract_kind": "structure",
            "state_signature": {
                "roles": [{"name": "self", "shape": {"fields": fields}}],
                "compatibility": "static"
            },
            "user_request_texts": [],
            "review_records": []
        }),
    );
}

fn function_binding(package: &mut Package, version_hash: &str, interface: &str, implementation: &str) {
    let signature = package
        .stage_function_signature(&json!({"parameters": [], "result": "I64"}))
        .unwrap();
    package.tables.get_mut("contracts").unwrap().insert(
        "contract".into(),
        json!({
            "contract_hash": "contract", "contract_kind": "function",
            "user_request_texts": [], "review_records": []
        }),
    );
    package.tables.get_mut("functions").unwrap().insert(
        implementation.into(),
        json!({
            "impl_hash": implementation, "function_signature_hash": signature,
            "canonical_body": "{ 0 }", "arch": "", "os": "",
            "provided_contract_hash": "contract"
        }),
    );
    package.tables.get_mut("interfaces").unwrap().insert(
        interface.into(),
        json!({"interface_hash": interface, "name": format!("pkg.{interface}"), "public_contract_hash": "contract"}),
    );
    package.tables.get_mut("bindings").unwrap().insert(
        format!("{version_hash}:{interface}::").into(),
        json!({
            "version_hash": version_hash, "interface_hash": interface,
            "arch": "", "os": "", "impl_hash": implementation
        }),
    );
}

fn set_version(package: &mut Package, version_hash: &str, version: &str) {
    let digest = package.version_selection_digest(version_hash).unwrap();
    package.tables.get_mut("versions").unwrap().insert(
        version_hash.into(),
        json!({"version_hash": version_hash, "version": version, "binding_hash": digest}),
    );
}

fn load_graph_from(package: &Package) -> llmlang_spg::Result<llmlang_spg::Graph> {
    let area = tempfile::tempdir().unwrap();
    let path = area.path().join("package");
    save(&path, package, SaveOptions::default()).unwrap();
    load_graph(&path, &[STRUCTURE_LANGUAGE_VERSION], GraphLoadOptions::default())
}

#[test]
fn structure_declarations_are_edition_gated() {
    assert!(!supports_structures(llmlang_spg::LANGUAGE_VERSION));
    assert!(supports_structures(STRUCTURE_LANGUAGE_VERSION));
    let mut scalar = Package::empty(Manifest {
        language_version: llmlang_spg::LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    });
    let error =
        canonicalize_declaration(&scalar.manifest, &StructureCatalog::new(), &point_authored())
            .unwrap_err();
    assert!(error
        .to_string()
        .contains("structure declarations require language edition 1.5.8.0.0"));
    let error = StructureDeclaration::decode(&scalar.manifest, &point_authored()).unwrap_err();
    assert!(error.to_string().contains("structure declarations require"));
    let declaration = StructureDeclaration::decode(&structures_package().manifest, &point_authored()).unwrap();
    let resolved = StructureResolver::new();
    let error = scalar
        .stage_structure(&declaration, &json!({}), &resolved)
        .unwrap_err();
    assert!(error.to_string().contains("structure declarations require"));
    let error = scalar
        .stage_structure_binding("v", "geom.Point", "sha256:unused")
        .unwrap_err();
    assert!(error.to_string().contains("structure declarations require"));
    let error = scalar
        .stage_structure_layout("sha256:unused", &json!({"t": 1}), &json!({}))
        .unwrap_err();
    assert!(error.to_string().contains("structure declarations require"));
}

#[test]
fn same_shape_shares_type_identity_and_differs_by_names_or_contracts() {
    let mut package = structures_package();
    let first = stage_point(&mut package);
    let mut renamed = point_authored();
    renamed["fields"][0]["name"] = json!("row");
    renamed["fields"][1]["name"] = json!("column");
    let second = stage_authored(&mut package, &renamed);
    assert_eq!(first.identity_hash, second.identity_hash);
    assert_eq!(first.type_hash, second.type_hash);
    assert_ne!(first.struct_impl_hash, second.struct_impl_hash);

    // A different representation keeps the shape but changes type identity.
    let third = {
        let declaration =
            canonicalize_declaration(&package.manifest, &StructureCatalog::new(), &point_authored())
                .unwrap();
        let resolved = resolver_with(&package);
        package
            .stage_structure(&declaration, &json!({"representation": "c"}), &resolved)
            .unwrap()
    };
    assert_eq!(third.identity_hash, first.identity_hash);
    assert_ne!(third.type_hash, first.type_hash);
    assert_ne!(third.struct_impl_hash, first.struct_impl_hash);
}

#[test]
fn contract_attachment_changes_declaration_identity_only() {
    let mut package = structures_package();
    let declaration =
        canonicalize_declaration(&package.manifest, &StructureCatalog::new(), &point_authored())
            .unwrap();
    let plain = stage_point(&mut package);
    structure_contract(&mut package, &fake_hash('c'), &declaration);
    let mut attached = declaration.clone();
    attached.contract_hash = Some(fake_hash('c'));
    let resolved = resolver_with(&package);
    let identities = package
        .stage_structure(&attached, &json!({}), &resolved)
        .unwrap();
    assert_eq!(identities.identity_hash, plain.identity_hash);
    assert_eq!(identities.type_hash, plain.type_hash);
    assert_ne!(identities.struct_impl_hash, plain.struct_impl_hash);
    let row = &package.tables["structures"][&identities.struct_impl_hash];
    assert_eq!(row["contract_hash"], json!(&fake_hash('c')));
    assert_eq!(
        row["canonical_declaration"]["contract_hash"],
        json!(&fake_hash('c'))
    );
}

#[test]
fn field_and_parent_name_rules_are_enforced() {
    let package = structures_package();
    let mut duplicate = point_authored();
    duplicate["fields"][1]["name"] = json!("x");
    let error = StructureDeclaration::decode(&package.manifest, &duplicate).unwrap_err();
    assert!(error.to_string().contains("duplicate structure field"));

    let mut collides = point_authored();
    collides["parents"] =
        json!([{"name": "x", "struct_impl_hash": &format!("sha256:{}", "a".repeat(64))}]);
    let error = StructureDeclaration::decode(&package.manifest, &collides).unwrap_err();
    assert!(error.to_string().contains("collides with an own field"));

    let mut aliased = point_authored();
    aliased["parents"] = json!([
        {"name": "base", "struct_impl_hash": &format!("sha256:{}", "a".repeat(64))},
        {"name": "base", "struct_impl_hash": &format!("sha256:{}", "b".repeat(64))}
    ]);
    let error = StructureDeclaration::decode(&package.manifest, &aliased).unwrap_err();
    assert!(error.to_string().contains("duplicate parent alias"));

    let mut unqualified = point_authored();
    unqualified["name"] = json!("Point");
    let error = StructureDeclaration::decode(&package.manifest, &unqualified).unwrap_err();
    assert!(error.to_string().contains("qualified identifier"));

    // A canonical declaration cannot carry method implementation pins: the
    // payload has exactly the ADR's fields and any extra key is rejected.
    let mut method_pins = point_authored();
    method_pins["methods"] = json!([]);
    let error = StructureDeclaration::decode(&package.manifest, &method_pins).unwrap_err();
    assert!(error.to_string().contains("unknown field"));

    // A call-pin pair inside a field descriptor is not a valid type form.
    let mut call_pins = point_authored();
    call_pins["fields"][0]["type"] =
        json!({"callee_impl_hash": "sha256:call", "required_contract_hash": "sha256:c"});
    let error = StructureDeclaration::decode(&package.manifest, &call_pins).unwrap_err();
    assert!(error.to_string().contains("structure reference"));
}

#[test]
fn graph_rows_keep_shared_type_identity_with_distinct_declarations() {
    let mut package = structures_package();
    let first = stage_point(&mut package);
    let mut renamed = point_authored();
    renamed["fields"][0]["name"] = json!("row");
    renamed["fields"][1]["name"] = json!("column");
    let second = stage_authored(&mut package, &renamed);
    let graph = load_graph_from(&package).unwrap();
    let Row::Structure(left) = &graph
        .get("structures", &[&first.struct_impl_hash])
        .unwrap()
        .object()
        .row
    else {
        panic!("expected a structure row")
    };
    let Row::Structure(right) = &graph
        .get("structures", &[&second.struct_impl_hash])
        .unwrap()
        .object()
        .row
    else {
        panic!("expected a structure row")
    };
    assert_eq!(left.type_hash, right.type_hash);
    assert_ne!(left.struct_impl_hash, right.struct_impl_hash);
    let Row::StructureType(shared) =
        &graph.get("structure_types", &[&left.type_hash]).unwrap().object().row
    else {
        panic!("expected a structure type row")
    };
    assert_eq!(shared.identity_hash, first.identity_hash);
}

#[test]
fn representation_requirements_change_type_identity_not_shape() {
    let normalized =
        validate_representation_requirements(&json!({"representation": "default"})).unwrap();
    assert_eq!(normalized, json!({}));
    let first = structure_type_hash(&sample_identity(), &json!({})).unwrap();
    let second = structure_type_hash(&sample_identity(), &json!({"representation": "c"})).unwrap();
    let repeated =
        structure_type_hash(&sample_identity(), &json!({"representation": "default"})).unwrap();
    assert_eq!(first, repeated);
    assert_ne!(first, second);
    assert!(validate_representation_requirements(&json!({"alignment": 8})).is_err());
    assert!(
        validate_representation_requirements(&json!({"representation": "c", "alignment": 12}))
            .is_err()
    );
    assert!(validate_representation_requirements(
        &json!({"representation": "c", "alignment": 16, "packed": true})
    )
    .is_ok());
    assert!(validate_representation_requirements(&json!({"unknown": true})).is_err());
}

fn sample_identity() -> String {
    structure_identity_hash(STRUCT_AGGREGATE_KIND, &[json!("I64"), json!("I64")]).unwrap()
}

#[test]
fn layout_identity_changes_without_changing_the_declaration() {
    let mut package = structures_package();
    let point = stage_point(&mut package);
    let profile_linux = json!({"arch": "x86_64", "os": "linux", "abi": "sysv"});
    let profile_windows = json!({"arch": "x86_64", "os": "windows", "abi": "win64"});
    let descriptor = json!({"size": 16, "alignment": 8, "field_offsets": [0, 8], "array_stride": 16});
    let first = package
        .stage_structure_layout(&point.type_hash, &profile_linux, &descriptor)
        .unwrap();
    let second = package
        .stage_structure_layout(&point.type_hash, &profile_windows, &descriptor)
        .unwrap();
    assert_ne!(first, second);
    let profile_v2 = json!({"arch": "x86_64", "os": "linux", "abi": "sysv", "version": 2});
    let repacked = package
        .stage_structure_layout(
            &point.type_hash,
            &profile_v2,
            &json!({"size": 16, "alignment": 8, "field_offsets": [0, 8], "array_stride": 16, "padding": []}),
        )
        .unwrap();
    assert_ne!(first, repacked);
    let restaged = package
        .stage_structure_layout(&point.type_hash, &profile_linux, &descriptor)
        .unwrap();
    assert_eq!(first, restaged);
    // The language declaration is untouched by layout derivation.
    assert!(package
        .stage_structure_layout(&point.type_hash, &profile_linux, &json!({"size": 24}))
        .is_err());
    assert!(structure_layout_hash("sha256:short", &profile_linux, &descriptor).is_err());

    let graph = load_graph_from(&package).unwrap();
    assert_eq!(
        graph.get("structure_layouts", &[&first]).unwrap().object().content_hash,
        content_hash(&first, &package.tables["structure_layouts"][&first]).unwrap()
    );
}

#[test]
fn layout_descriptor_conflicts_are_rejected_at_load() {
    let mut package = structures_package();
    let point = stage_point(&mut package);
    let profile = json!({"arch": "x86_64", "os": "linux"});
    let first = package
        .stage_structure_layout(&point.type_hash, &profile, &json!({"size": 16}))
        .unwrap();
    // A forged second descriptor for the same type and profile is valid in
    // isolation and fails the uniqueness pass at load.
    let second = structure_layout_hash(&point.type_hash, &profile, &json!({"size": 24})).unwrap();
    package.tables.get_mut("structure_layouts").unwrap().insert(
        second.clone(),
        json!({
            "layout_hash": second, "type_hash": point.type_hash,
            "target_abi_profile": profile, "layout_descriptor": {"size": 24}
        }),
    );
    let error = load_graph_from(&package).unwrap_err();
    assert!(error.to_string().contains("conflicting layout"));
    let _ = first;
}

#[test]
fn versions_bind_the_same_name_and_callers_keep_their_original_hash() {
    let mut package = structures_package();
    let old = stage_point(&mut package);
    let mut extended = point_authored();
    extended["fields"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name": "z", "type": "I64"}));
    let new = stage_authored(&mut package, &extended);

    let v1 = "sha256:version-one";
    let v2 = "sha256:version-two";
    package
        .stage_structure_binding(v1, "geom.Point", &old.struct_impl_hash)
        .unwrap();
    package
        .stage_structure_binding(v2, "geom.Point", &new.struct_impl_hash)
        .unwrap();

    let catalog_v1 = StructureCatalog::from_version(&package, v1).unwrap();
    let catalog_v2 = StructureCatalog::from_version(&package, v2).unwrap();
    assert_eq!(catalog_v1.resolve("geom.Point"), Some(old.struct_impl_hash.as_str()));
    assert_eq!(catalog_v2.resolve("geom.Point"), Some(new.struct_impl_hash.as_str()));

    // A caller authored against the old version canonicalizes to the old hash.
    let resolved_parameter =
        canonicalize_type_descriptor(&package.manifest, &catalog_v1, &json!("geom.Point")).unwrap();
    assert_eq!(resolved_parameter, structure_reference(&old.struct_impl_hash).unwrap());
    let typed = json!({
        "parameters": [
            {"name": "self", "type": resolved_parameter},
            {"name": "amount", "type": "I64"}
        ],
        "result": "I64"
    });
    let signature = package.stage_function_signature(&typed).unwrap();
    function_binding(&mut package, v1, "deposit", "deposit_impl");
    set_version(&mut package, v1, "1.0.0");
    set_version(&mut package, v2, "2.0.0");

    let area = tempfile::tempdir().unwrap();
    let path = area.path().join("package");
    save(&path, &package, SaveOptions::default()).unwrap();
    let graph = load_graph(&path, &[STRUCTURE_LANGUAGE_VERSION], GraphLoadOptions::default()).unwrap();
    let stored = graph.get("function_signatures", &[&signature]).unwrap();
    let Row::SignatureRow(row) = &stored.object().row else {
        panic!("expected a signature row")
    };
    assert!(row.function_signature_content.contains(&old.struct_impl_hash));
    assert!(!row.function_signature_content.contains(&new.struct_impl_hash));
    assert!(stored.outgoing().any(|(relation, node)| relation == Relation::Structure
        && node.object().storage_key == old.struct_impl_hash));

    // Both versions still resolve their own declaration for the same name.
    let binding_v1 = graph.get("structure_bindings", &[v1, "geom.Point"]).unwrap();
    let binding_v2 = graph.get("structure_bindings", &[v2, "geom.Point"]).unwrap();
    let Row::StructureBinding(first) = &binding_v1.object().row else { panic!() };
    let Row::StructureBinding(second) = &binding_v2.object().row else { panic!() };
    assert_eq!(first.struct_impl_hash, old.struct_impl_hash);
    assert_eq!(second.struct_impl_hash, new.struct_impl_hash);
}

#[test]
fn selection_digest_covers_structure_bindings_and_preserves_scalar_digests() {
    let mut package = structures_package();
    let point = stage_point(&mut package);
    let v1 = "sha256:version-one";
    let scalar_digest = package.version_selection_digest(v1).unwrap();
    assert_eq!(
        scalar_digest,
        format!(
            "sha256:{}",
            content_hash("llmlang-server-bindings-v3", &json!({"bindings": []})).unwrap()
        )
    );
    package
        .stage_structure_binding(v1, "geom.Point", &point.struct_impl_hash)
        .unwrap();
    let with_structure = package.version_selection_digest(v1).unwrap();
    assert_ne!(scalar_digest, with_structure);
    let structure_rows: Vec<&Value> = package.tables["structure_bindings"]
        .values()
        .filter(|row| row["version_hash"].as_str() == Some(v1))
        .collect();
    assert_eq!(with_structure, selection_digest(&[], &structure_rows).unwrap());
    // Rebinding the same name to a different declaration changes the digest.
    let mut renamed = point_authored();
    renamed["fields"][0]["name"] = json!("row");
    let other = stage_authored(&mut package, &renamed);
    package
        .stage_structure_binding(v1, "geom.Point", &other.struct_impl_hash)
        .unwrap();
    assert_ne!(with_structure, package.version_selection_digest(v1).unwrap());
}

#[test]
fn version_binding_names_must_agree_and_tampered_digests_fail_at_load() {
    let mut package = structures_package();
    let point = stage_point(&mut package);
    let v1 = "sha256:version-one";
    let error = package
        .stage_structure_binding(v1, "other.Point", &point.struct_impl_hash)
        .unwrap_err();
    assert!(error.to_string().contains("does not agree"));
    let error = package
        .stage_structure_binding(v1, "geom.Point", &format!("sha256:{}", "3".repeat(64)))
        .unwrap_err();
    assert!(error.to_string().contains("missing declaration"));

    package
        .stage_structure_binding(v1, "geom.Point", &point.struct_impl_hash)
        .unwrap();
    set_version(&mut package, v1, "1.0.0");
    let graph = load_graph_from(&package).unwrap();
    assert!(graph.get("structure_bindings", &[v1, "geom.Point"]).is_some());

    // A hand-crafted selection whose name disagrees with the declaration's
    // own name fails the load even with a consistent selection digest.
    let mut forged = package.clone();
    let bindings = forged.tables.get_mut("structure_bindings").unwrap();
    bindings.remove(&format!("{v1}:geom.Point"));
    bindings.insert(
        format!("{v1}:other.Point"),
        json!({
            "version_hash": v1, "name": "other.Point",
            "struct_impl_hash": point.struct_impl_hash,
        }),
    );
    let digest = forged.version_selection_digest(v1).unwrap();
    forged
        .tables
        .get_mut("versions")
        .unwrap()
        .get_mut(v1)
        .unwrap()["binding_hash"] = json!(digest);
    let error = load_graph_from(&forged).unwrap_err();
    assert!(error.to_string().contains("does not agree"), "{}", error.to_string());

    let mut tampered = package.clone();
    let digest = package.version_selection_digest(v1).unwrap();
    let mut digest_chars: Vec<char> = digest.chars().collect();
    let last = digest_chars.last_mut().unwrap();
    *last = if *last == '0' { '1' } else { '0' };
    tampered.tables.get_mut("versions").unwrap().get_mut(v1).unwrap()["binding_hash"] =
        json!(digest_chars.into_iter().collect::<String>());
    let error = load_graph_from(&tampered).unwrap_err();
    assert!(error.to_string().contains("selection digest"));
}

#[test]
fn golden_hash_reference_spelling_round_trips() {
    let mut package = structures_package();
    let point = stage_point(&mut package);
    let golden = structure_reference(&point.struct_impl_hash).unwrap();
    assert_eq!(golden, json!({"struct_impl_hash": point.struct_impl_hash}));

    // Declaration: an authored nested field canonicalizes to the golden spelling.
    let authored = json!({
        "name": "geom.Circle",
        "fields": [
            {"name": "center", "type": "geom.Point"},
            {"name": "radius", "type": "U64"}
        ],
        "parents": [],
        "field_access": "open",
        "copy_policy": "structural"
    });
    let mut bound = package.clone();
    bound
        .stage_structure_binding("sha256:catalog-version", "geom.Point", &point.struct_impl_hash)
        .unwrap();
    let catalog = StructureCatalog::from_version(&bound, "sha256:catalog-version").unwrap();
    let circle = canonicalize_declaration(&package.manifest, &catalog, &authored).unwrap();
    assert_eq!(circle.fields[0].r#type, golden);
    let resolved = resolver_with(&package);
    let circle_id = package.stage_structure(&circle, &json!({}), &resolved).unwrap();

    // Parent pins use the same exact spelling.
    let child = json!({
        "name": "geom.Tagged",
        "fields": [{"name": "label", "type": "I64"}],
        "parents": [{"name": "base", "struct_impl_hash": circle_id.struct_impl_hash}],
        "field_access": "owner",
        "copy_policy": "forbidden"
    });
    let child_declaration = canonicalize_declaration(&package.manifest, &catalog, &child).unwrap();
    assert_eq!(
        child_declaration.parents[0].struct_impl_hash,
        circle_id.struct_impl_hash
    );
    assert_eq!(child_declaration.copy_policy, CopyPolicy::Forbidden);
    assert_eq!(child_declaration.field_access, FieldAccess::Owner);
    let resolved = resolver_with(&package);
    let child_id = package
        .stage_structure(&child_declaration, &json!({}), &resolved)
        .unwrap();
    let child_row = package.tables["structures"][&child_id.struct_impl_hash].clone();
    assert!(child_row["canonical_declaration"]
        .to_string()
        .contains(&circle_id.struct_impl_hash));

    // Receiver-shaped signature parameters use the golden spelling in text.
    let text = format!(
        "(self: {{\"struct_impl_hash\":\"{}\"}}, amount: I64) -> I64",
        point.struct_impl_hash
    );
    let signature = parse_function_signature(&package.manifest, &text).unwrap();
    assert_eq!(
        signature.typed["parameters"][0]["type"],
        json!({"struct_impl_hash": point.struct_impl_hash})
    );
    let hash = package.stage_function_signature(&signature.typed).unwrap();
    assert_eq!(
        package.tables["function_signatures"][&hash]["function_signature_content"],
        json!(text)
    );

    // A parent contributes its structural identity to the member sequence.
    let point_type = &package.tables["structure_types"][&point.type_hash];
    let circle_type = &package.tables["structure_types"][&circle_id.type_hash];
    assert_eq!(circle_type["ordered_member_types"][0], point_type["identity_hash"]);
    assert_eq!(circle_type["ordered_member_types"][1], json!("U64"));

    // Round trip through disk and a fresh graph load.
    let graph = load_graph_from(&package).unwrap();
    let child_node = graph.get("structures", &[&child_id.struct_impl_hash]).unwrap();
    assert_eq!(
        child_node.object().content_hash,
        content_hash(&child_id.struct_impl_hash, &child_row).unwrap()
    );
    assert!(child_node.outgoing().any(|(relation, node)| relation == Relation::Structure
        && node.object().storage_key == circle_id.struct_impl_hash));
}

#[test]
fn copy_policy_propagates_from_parents() {
    let mut package = structures_package();
    let mut forbidden = point_authored();
    forbidden["copy_policy"] = json!("forbidden");
    let base = stage_authored(&mut package, &forbidden);
    let catalog = StructureCatalog::new();
    let mut child = json!({
        "name": "geom.Child",
        "fields": [],
        "parents": [{"name": "base", "struct_impl_hash": base.struct_impl_hash}],
        "field_access": "open",
        "copy_policy": "structural"
    });
    let child_declaration = canonicalize_declaration(&package.manifest, &catalog, &child).unwrap();
    let resolved = resolver_with(&package);
    let error = package
        .stage_structure(&child_declaration, &json!({}), &resolved)
        .unwrap_err();
    assert!(error.to_string().contains("copy"));
    child["copy_policy"] = json!("forbidden");
    let child_declaration = canonicalize_declaration(&package.manifest, &catalog, &child).unwrap();
    let resolved = resolver_with(&package);
    let child_id = package
        .stage_structure(&child_declaration, &json!({}), &resolved)
        .unwrap();
    // The parent contributes its identity as the child's first member.
    let child_type = &package.tables["structure_types"][&child_id.type_hash];
    assert_eq!(child_type["ordered_member_types"][0], json!(base.identity_hash));
}

#[test]
fn staging_rejects_missing_pins() {
    let mut package = structures_package();
    let unresolved = format!("sha256:{}", "c".repeat(64));

    // Authored names must exist in the selected catalog.
    let mut orphan = point_authored();
    orphan["fields"][0]["type"] = json!("geom.Missing");
    let error =
        canonicalize_declaration(&package.manifest, &StructureCatalog::new(), &orphan).unwrap_err();
    assert!(error.to_string().contains("not selected by the catalog"));

    // An exact reference to an unstaged revision cannot be staged.
    let mut with_reference = point_authored();
    with_reference["fields"][0]["type"] = json!({"struct_impl_hash": unresolved});
    let declaration = StructureDeclaration::decode(&package.manifest, &with_reference).unwrap();
    let error = package
        .stage_structure(&declaration, &json!({}), &StructureResolver::new())
        .unwrap_err();
    assert!(error
        .to_string()
        .contains("does not resolve in the authoring closure"));

    // Parent pins follow the same rule.
    let mut with_parent = point_authored();
    with_parent["parents"] = json!([{"name": "base", "struct_impl_hash": unresolved}]);
    let declaration = StructureDeclaration::decode(&package.manifest, &with_parent).unwrap();
    let error = package
        .stage_structure(&declaration, &json!({}), &StructureResolver::new())
        .unwrap_err();
    assert!(error.to_string().contains("does not resolve"));
}

#[test]
fn by_value_cycles_are_rejected_by_staging_and_identity_construction() {
    // Authoring: every reference must resolve to an already-staged revision,
    // so mutually referencing declarations cannot be staged in any order.
    let mut package = structures_package();
    let unresolved = format!("sha256:{}", "d".repeat(64));
    let mut first = point_authored();
    first["name"] = json!("geom.A");
    first["fields"][0]["type"] = json!({"struct_impl_hash": unresolved});
    let declaration = StructureDeclaration::decode(&package.manifest, &first).unwrap();
    let error = package
        .stage_structure(&declaration, &json!({}), &StructureResolver::new())
        .unwrap_err();
    assert!(error.to_string().contains("does not resolve"));

    // Import: declaration identities hash their exact pins, so a consistent
    // row set with a reference cycle would need a hash fixed point. A forged
    // sequential attempt leaves one reference dangling, which the missing-pin
    // check rejects.
    let member_a = json!(format!("sha256:{}", "1".repeat(64)));
    let member_b = json!(format!("sha256:{}", "2".repeat(64)));
    let identity_a = structure_identity_hash(STRUCT_AGGREGATE_KIND, &[member_a.clone()]).unwrap();
    let identity_b = structure_identity_hash(STRUCT_AGGREGATE_KIND, &[member_b.clone()]).unwrap();
    let type_a = structure_type_hash(&identity_a, &json!({})).unwrap();
    let type_b = structure_type_hash(&identity_b, &json!({})).unwrap();

    let mut package = structures_package();
    let placeholder_b = format!("sha256:{}", "b".repeat(64));
    let mut declaration_b = point_authored();
    declaration_b["name"] = json!("cycle.B");
    declaration_b["fields"][0]["type"] = json!({"struct_impl_hash": placeholder_b});
    let declaration_b = StructureDeclaration::decode(&package.manifest, &declaration_b).unwrap();
    let hash_b = structure_declaration_hash(&type_b, &declaration_b).unwrap();
    let mut declaration_a = point_authored();
    declaration_a["name"] = json!("cycle.A");
    declaration_a["fields"][0]["type"] = json!({"struct_impl_hash": hash_b});
    let declaration_a = StructureDeclaration::decode(&package.manifest, &declaration_a).unwrap();
    let hash_a = structure_declaration_hash(&type_a, &declaration_a).unwrap();
    // B is restaged to point back at A's real identity, which moves B's own
    // identity away from the reference A recorded.
    let mut declaration_b = declaration_b.clone();
    declaration_b.fields[0].r#type = structure_reference(&hash_a).unwrap();
    let moved_b = structure_declaration_hash(&type_b, &declaration_b).unwrap();

    package.tables.get_mut("structures").unwrap().insert(
        hash_a.clone(),
        json!({
            "struct_impl_hash": hash_a, "type_hash": type_a,
            "canonical_declaration": declaration_a.canonical_value()
        }),
    );
    package.tables.get_mut("structures").unwrap().insert(
        moved_b.clone(),
        json!({
            "struct_impl_hash": moved_b, "type_hash": type_b,
            "canonical_declaration": declaration_b.canonical_value()
        }),
    );
    for (type_hash, member) in [(&type_a, &member_a), (&type_b, &member_b)] {
        package.tables.get_mut("structure_types").unwrap().insert(
            type_hash.clone(),
            json!({
                "type_hash": type_hash,
                "identity_hash": structure_identity_hash(STRUCT_AGGREGATE_KIND, &[member.clone()]).unwrap(),
                "aggregate_kind": STRUCT_AGGREGATE_KIND,
                "ordered_member_types": [member.clone()],
                "representation_requirements": {}
            }),
        );
    }
    let error = load_graph_from(&package).unwrap_err();
    assert!(error.to_string().contains("missing"));
}

#[test]
fn graph_rejects_field_mismatches_and_inconsistent_type_rows() {
    let mut package = structures_package();
    let point = stage_point(&mut package);

    // Field/type mismatch: build hash-consistent rows whose declaration field
    // types disagree with the type row members.
    let identity = structure_identity_hash(STRUCT_AGGREGATE_KIND, &[json!("I64"), json!("I64")]).unwrap();
    let type_hash = structure_type_hash(&identity, &json!({})).unwrap();
    let mut mismatched = point_authored();
    mismatched["fields"][1]["type"] = json!("Bool");
    let declaration = StructureDeclaration::decode(&package.manifest, &mismatched).unwrap();
    let mismatch_hash = structure_declaration_hash(&type_hash, &declaration).unwrap();
    let mut fixture = structures_package();
    fixture.tables.get_mut("structures").unwrap().insert(
        mismatch_hash.clone(),
        json!({
            "struct_impl_hash": mismatch_hash, "type_hash": type_hash,
            "canonical_declaration": declaration.canonical_value()
        }),
    );
    fixture.tables.get_mut("structure_types").unwrap().insert(
        type_hash.clone(),
        json!({
            "type_hash": type_hash, "identity_hash": identity,
            "aggregate_kind": STRUCT_AGGREGATE_KIND,
            "ordered_member_types": [json!("I64"), json!("I64")],
            "representation_requirements": {}
        }),
    );
    let error = load_graph_from(&fixture).unwrap_err();
    assert!(error.to_string().contains("member"));

    // Forged declaration: the payload no longer matches the row key.
    let mut forged = package.clone();
    let row = forged
        .tables
        .get_mut("structures")
        .unwrap()
        .get_mut(&point.struct_impl_hash)
        .unwrap();
    let mut declaration = row["canonical_declaration"].clone();
    declaration["fields"][0]["name"] = json!("row");
    row["canonical_declaration"] = declaration;
    let error = load_graph_from(&forged).unwrap_err();
    assert!(error.to_string().contains("declaration identity"));

    // Forged type identity: the type row no longer matches its members.
    let mut forged_type = package.clone();
    let row = forged_type
        .tables
        .get_mut("structure_types")
        .unwrap()
        .get_mut(&point.type_hash)
        .unwrap();
    row["ordered_member_types"] = json!(["I64"]);
    let error = load_graph_from(&forged_type).unwrap_err();
    assert!(error.to_string().contains("identity"));

    // Unknown member kinds are rejected.
    let mut unknown_member = package.clone();
    let row = unknown_member
        .tables
        .get_mut("structure_types")
        .unwrap()
        .get_mut(&point.type_hash)
        .unwrap();
    row["ordered_member_types"] = json!(["I64", "Mystery"]);
    let error = load_graph_from(&unknown_member).unwrap_err();
    assert!(error.to_string().contains("member kind"));

    // Scalar structures keep the known aggregate kind.
    let mut wrong_kind = package.clone();
    let row = wrong_kind
        .tables
        .get_mut("structure_types")
        .unwrap()
        .get_mut(&point.type_hash)
        .unwrap();
    row["aggregate_kind"] = json!("union");
    let error = load_graph_from(&wrong_kind).unwrap_err();
    assert!(error.to_string().contains("aggregate kind"));
}

#[test]
fn contract_attachments_are_validated() {
    let mut package = structures_package();
    let declaration =
        canonicalize_declaration(&package.manifest, &StructureCatalog::new(), &point_authored())
            .unwrap();
    let mut attached = declaration.clone();
    attached.contract_hash = Some(fake_hash('c'));
    let resolved = resolver_with(&package);

    // Unknown contract reference.
    let error = package
        .stage_structure(&attached, &json!({}), &resolved)
        .unwrap_err();
    assert!(error.to_string().contains("attached contract"));

    // Wrong contract kind.
    structure_contract(&mut package, &fake_hash('c'), &declaration);
    package
        .tables
        .get_mut("contracts")
        .unwrap()
        .get_mut(&fake_hash('c'))
        .unwrap()["contract_kind"] = json!("function");
    let error = package
        .stage_structure(&attached, &json!({}), &resolved)
        .unwrap_err();
    assert!(error.to_string().contains("structure contract"));

    // Incompatible state signature.
    let mut row = package.tables["contracts"][&fake_hash('c')].clone();
    row["contract_kind"] = json!("structure");
    row["state_signature"]["roles"][0]["shape"]["fields"][1]["type"] = json!("Bool");
    package
        .tables
        .get_mut("contracts")
        .unwrap()
        .insert(fake_hash('c'), row);
    let error = package
        .stage_structure(&attached, &json!({}), &resolved)
        .unwrap_err();
    assert!(error.to_string().contains("state signature"));

    // The matching attachment succeeds.
    structure_contract(&mut package, &fake_hash('c'), &declaration);
    let identities = package
        .stage_structure(&attached, &json!({}), &resolved)
        .unwrap();

    // Payload/column disagreement fails the load.
    let mut tampered = package.clone();
    tampered
        .tables
        .get_mut("structures")
        .unwrap()
        .get_mut(&identities.struct_impl_hash)
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove("contract_hash");
    let error = load_graph_from(&tampered).unwrap_err();
    assert!(error.to_string().contains("contract"));
}

#[test]
fn catalog_resolution_rejects_unknown_names_and_conflicts() {
    let mut package = structures_package();
    let point = stage_point(&mut package);
    let error = canonicalize_type_descriptor(
        &package.manifest,
        &StructureCatalog::new(),
        &json!("geom.Point"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("not selected by the catalog"));
    let mut catalog = StructureCatalog::new();
    assert!(catalog.resolve("geom.Point").is_none());
    catalog.insert("geom.Point", &point.struct_impl_hash).unwrap();
    assert_eq!(
        canonicalize_type_descriptor(&package.manifest, &catalog, &json!("geom.Point")).unwrap(),
        structure_reference(&point.struct_impl_hash).unwrap()
    );
    assert!(catalog.insert("geom.Point", &format!("sha256:{}", "4".repeat(64))).is_err());
    assert!(catalog.insert("Point", &point.struct_impl_hash).is_err());
    let error =
        canonicalize_type_descriptor(&package.manifest, &catalog, &json!({"nested": {}})).unwrap_err();
    assert!(error.to_string().contains("type descriptor"));
    let error =
        canonicalize_type_descriptor(&package.manifest, &catalog, &json!("Mystery")).unwrap_err();
    assert!(error.to_string().contains("not selected"));
}

#[test]
fn scalar_field_types_follow_their_edition_gates() {
    let package = structures_package();
    // The structure edition carries the accumulated scalar features.
    for name in ["Bool", "Unit", "I8", "I64", "U64", "F64", "Vector<U8,16>"] {
        let mut vector = point_authored();
        vector["name"] = json!("geom.Typed");
        vector["fields"][0]["type"] = json!(name);
        assert!(
            StructureDeclaration::decode(&package.manifest, &vector).is_ok(),
            "{name} should be available"
        );
    }
    let mut unknown = point_authored();
    unknown["fields"][0]["type"] = json!("Mystery");
    let error = StructureDeclaration::decode(&package.manifest, &unknown).unwrap_err();
    assert!(error.to_string().contains("unknown scalar field type"));

    // Earlier editions do not define structure declarations at all.
    let mut scalar = Package::empty(Manifest {
        language_version: llmlang_spg::LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    });
    assert!(StructureDeclaration::decode(&scalar.manifest, &point_authored()).is_err());
}

#[test]
fn dependency_imported_type_pins_resolve_in_the_closure() {
    let area = tempfile::tempdir().unwrap();
    // The dependency declares and selects geom.Point under its own version.
    let mut dependency = structures_package();
    let point = stage_point(&mut dependency);
    let dependency_version = "sha256:dependency-version";
    dependency
        .stage_structure_binding(dependency_version, "geom.Point", &point.struct_impl_hash)
        .unwrap();
    set_version(&mut dependency, dependency_version, "1.0.0");
    let dependency_path = area.path().join("dependency");
    save(&dependency_path, &dependency, SaveOptions::default()).unwrap();
    let dependency_graph =
        load_graph(&dependency_path, &[STRUCTURE_LANGUAGE_VERSION], GraphLoadOptions::default())
            .unwrap();

    // The dependent package imports geom.Point by authored name and pins the
    // exact dependency declaration in its own closure.
    let mut dependent = structures_package();
    dependent
        .manifest
        .dependencies
        .insert("geom".into(), "exact-pin".into());
    let imported = StructureCatalog::from_version(&dependency, dependency_version).unwrap();
    let authored = json!({
        "name": "maps.Line",
        "fields": [
            {"name": "start", "type": "geom.Point"},
            {"name": "end", "type": "geom.Point"}
        ],
        "parents": [],
        "field_access": "open",
        "copy_policy": "structural"
    });
    let line = canonicalize_declaration(&dependent.manifest, &imported, &authored).unwrap();
    assert_eq!(line.fields[0].r#type, structure_reference(&point.struct_impl_hash).unwrap());
    let mut resolved = StructureResolver::new();
    resolved.insert_package(&dependency).unwrap();
    let line_id = dependent
        .stage_structure(&line, &json!({}), &resolved)
        .unwrap();
    let dependent_version = "sha256:dependent-version";
    dependent
        .stage_structure_binding(dependent_version, "maps.Line", &line_id.struct_impl_hash)
        .unwrap();
    set_version(&mut dependent, dependent_version, "1.0.0");

    // Without the dependency graph the imported pin is missing.
    let path = area.path().join("dependent");
    save(&path, &dependent, SaveOptions::default()).unwrap();
    let error = load_graph(&path, &[STRUCTURE_LANGUAGE_VERSION], GraphLoadOptions::default())
        .unwrap_err();
    assert!(error.to_string().contains("missing"));
    let resolve = || GraphLoadOptions {
        dependencies: BTreeMap::from([("exact-pin", &dependency_graph)]),
        ..Default::default()
    };
    let graph = load_graph(&path, &[STRUCTURE_LANGUAGE_VERSION], resolve()).unwrap();
    let line_row = graph
        .get("structures", &[&line_id.struct_impl_hash])
        .unwrap();
    assert!(line_row.outgoing().any(|(relation, node)| relation == Relation::Structure
        && node.object().storage_key == point.struct_impl_hash));

    // Fresh import resolves the same original hash.
    let fresh = load_graph(&path, &[STRUCTURE_LANGUAGE_VERSION], resolve()).unwrap();
    let Row::Structure(row) = &fresh
        .get("structures", &[&line_id.struct_impl_hash])
        .unwrap()
        .object()
        .row
    else {
        panic!("expected a structure row")
    };
    assert!(row.canonical_declaration.to_string().contains(&point.struct_impl_hash));
}

#[test]
fn scalar_package_identities_and_dumps_are_preserved() {
    let area = tempfile::tempdir().unwrap();
    let path = area.path().join("scalar");
    let mut package = Package::empty(Manifest {
        language_version: llmlang_spg::LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    });
    function_binding(&mut package, "v", "entry", "first");
    set_version(&mut package, "v", "1");
    save(&path, &package, SaveOptions::default()).unwrap();
    let before = package.tables.clone();
    let loaded = load(&path, &[llmlang_spg::LANGUAGE_VERSION], LoadOptions::default()).unwrap();
    assert_eq!(loaded.tables, before);
    // The scalar digest remains the published function-binding identity.
    let rows: Vec<&Value> = package.tables["bindings"].values().collect();
    assert_eq!(
        package.version_selection_digest("v").unwrap(),
        selection_digest(&rows, &[]).unwrap()
    );
    // Deterministic re-save keeps identical dumps.
    let again = area.path().join("again");
    save(&again, &package, SaveOptions::default()).unwrap();
    for table in llmlang_spg::TABLES {
        assert_eq!(
            std::fs::read(path.join(format!("{table}.dump"))).unwrap(),
            std::fs::read(again.join(format!("{table}.dump"))).unwrap()
        );
    }
    // Scalar graphs load exactly as before.
    let graph = load_graph(&path, &[llmlang_spg::LANGUAGE_VERSION], GraphLoadOptions::default()).unwrap();
    assert!(graph.get("structures", &[&format!("sha256:{}", "0".repeat(64))]).is_none());
}
