//! Profile identification and discrimination tests (plan item 024).
//!
//! The repository profiles are identified from the manifest members alone:
//! a `profile` member equal to the manifest's `language_version` selects the
//! unified profile, a registered historical name selects the historical
//! reader, and anything else is rejected. No test inspects a table set or a
//! record shape to name a profile.

use llmlang_spg::{
    language_component_registry_digest, load, load_graph, save, Graph, GraphLoadOptions,
    LoadOptions, Manifest, Package, SaveOptions, CALLABLE_EFFECTS_LANGUAGE_VERSION,
    EXACT_LAYOUTS_LANGUAGE_VERSION, SUPPORTED_LANGUAGE_VERSIONS, TABLES,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const DUMP_MAGIC: &[u8] = b"LLSPG\x0b\r\n";

fn unified_tables() -> Vec<&'static str> {
    let mut tables: Vec<_> = TABLES.to_vec();
    tables.push("imports");
    tables
}

/// Write a minimal empty package directory with a handcrafted manifest, so a
/// test can exercise any manifest shape without the writer's own spellings.
fn write_empty_package(path: &Path, manifest: &str) {
    fs::create_dir_all(path).unwrap();
    fs::write(path.join("manifest.json"), format!("{manifest}\n")).unwrap();
    for table in unified_tables() {
        fs::write(path.join(format!("{table}.dump")), DUMP_MAGIC).unwrap();
        fs::write(path.join(format!("{table}.index.json")), "{}\n").unwrap();
    }
}

fn unified_manifest(edition: &str) -> String {
    format!(
        r#"{{"profile":"{edition}","language_version":"{edition}","language_component_registry_digest":"{}"}}"#,
        language_component_registry_digest()
    )
}

fn historical_manifest(name: &str, edition: &str) -> String {
    format!(
        r#"{{"profile":"{name}","language_version":"{edition}","language_component_registry_digest":"{}","dependencies":{{}}}}"#,
        language_component_registry_digest()
    )
}

#[test]
fn manifest_members_identify_the_registered_profiles() {
    let root = tempfile::tempdir().unwrap();
    let versions = SUPPORTED_LANGUAGE_VERSIONS.to_vec();

    // Every supported edition identifies the unified profile through the
    // equality of the two manifest members (rule I-3).
    for edition in [CALLABLE_EFFECTS_LANGUAGE_VERSION, EXACT_LAYOUTS_LANGUAGE_VERSION] {
        let path = root.path().join(format!("unified-{edition}"));
        write_empty_package(&path, &unified_manifest(edition));
        let package = load(&path, &versions, LoadOptions::default()).unwrap();
        assert!(package.is_unified_profile(), "{edition}");
        assert_eq!(package.manifest.language_version, edition);
        assert!(package.tables.contains_key("imports"));
    }

    // The historical profiles keep their registered names and read as before.
    for (edition, name) in [
        (CALLABLE_EFFECTS_LANGUAGE_VERSION, "llmlang.spg.tables.v15"),
        (EXACT_LAYOUTS_LANGUAGE_VERSION, "llmlang.spg.tables.v16"),
    ] {
        let package = Package::empty(Manifest {
            language_version: edition.into(),
            language_component_registry_digest: language_component_registry_digest(),
            dependencies: Default::default(),
        });
        let path = root.path().join(format!("historical-{edition}"));
        save(&path, &package, SaveOptions::default()).unwrap();
        let stored = fs::read_to_string(path.join("manifest.json")).unwrap();
        assert!(stored.contains(&format!(r#""profile":"{name}""#)), "{stored}");
        let loaded = load(&path, &versions, LoadOptions::default()).unwrap();
        assert!(!loaded.is_unified_profile(), "{edition}");
        assert_eq!(loaded, package);
    }

    // Everything else is rejected before any table is read.
    let rejects = [
        (
            historical_manifest("llmlang.spg.tables.v18", CALLABLE_EFFECTS_LANGUAGE_VERSION),
            "unsupported repository profile",
        ),
        (
            // An unsupported edition never identifies a profile instance.
            unified_manifest("3.0.0.0.0"),
            "unsupported language_version",
        ),
        (
            historical_manifest("llmlang.spg.tables.v16", CALLABLE_EFFECTS_LANGUAGE_VERSION),
            "unsupported repository profile",
        ),
        (
            historical_manifest("llmlang.spg.tables.v17", EXACT_LAYOUTS_LANGUAGE_VERSION),
            "unsupported repository profile",
        ),
    ];
    for (index, (manifest, message)) in rejects.iter().enumerate() {
        let path = root.path().join(format!("reject-{index}"));
        write_empty_package(&path, manifest);
        let error = load(&path, &versions, LoadOptions::default()).unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
    }
}

#[test]
fn explicit_unified_registration_rejects_dependencies() {
    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: BTreeMap::from([("builtin".into(), "0.4.32".into())]),
    };
    let error = Package::empty(manifest)
        .as_unified_profile()
        .unwrap_err()
        .to_string();
    assert!(error.contains("cannot declare dependencies"), "{error}");
}

#[test]
fn unified_packages_fail_closed_on_graph_admission() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("unified");
    write_empty_package(&path, &unified_manifest(CALLABLE_EFFECTS_LANGUAGE_VERSION));
    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];

    let package = load(&path, versions, LoadOptions::default()).unwrap();
    assert!(package.is_unified_profile());

    // Graph admission for the unified profile is a later increment.
    let error = Graph::from_package(&package).unwrap_err().to_string();
    assert!(
        error.contains("unified profile graph admission is not implemented"),
        "{error}"
    );
    let error = load_graph(&path, versions, GraphLoadOptions::default())
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("unified profile graph admission is not implemented"),
        "{error}"
    );
}

#[test]
fn historical_manifests_of_shipped_packages_keep_reading() {
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    for entry in fs::read_dir(&packages).unwrap() {
        let path = entry.unwrap().path();
        if !path.join("manifest.json").is_file() {
            continue;
        }
        let stored = fs::read_to_string(path.join("manifest.json")).unwrap();
        let manifest: serde_json::Value = serde_json::from_str(&stored).unwrap();
        assert!(
            manifest["profile"].as_str().unwrap().starts_with("llmlang.spg.tables."),
            "{stored}"
        );
        let loaded = load(&path, SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default())
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert!(!loaded.is_unified_profile(), "{}", path.display());
        assert_eq!(loaded.manifest.language_version, manifest["language_version"]);
    }
}

#[test]
fn manifests_reject_members_that_no_profile_admits() {
    // A manifest member that no profile admits is rejected without falling
    // back to a historical reading.
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("unified-unknown-member");
    let manifest = format!(
        r#"{{"profile":"{}","language_version":"{}","language_component_registry_digest":"{}","imports_hint":{{}}}}"#,
        CALLABLE_EFFECTS_LANGUAGE_VERSION,
        CALLABLE_EFFECTS_LANGUAGE_VERSION,
        language_component_registry_digest()
    );
    write_empty_package(&path, &manifest);
    let error = load(
        &path,
        &[CALLABLE_EFFECTS_LANGUAGE_VERSION],
        LoadOptions::default(),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("unknown field `imports_hint`"), "{error}");
}

fn unified_import_fixtures() -> Vec<llmlang_spg::unified_imports::Import> {
    use llmlang_spg::unified_imports::{Import, ImportType};
    [
        ImportType::NativePackage,
        ImportType::SharedLibraryOnly,
        ImportType::SharedLibraryFirst,
        ImportType::StaticLibraryOnly,
        ImportType::StaticLibraryFirst,
    ]
    .into_iter()
    .map(|kind| Import {
        library: format!("exact.{}", kind.as_str()),
        kind,
        version: Some(if kind == ImportType::NativePackage {
            "ab".repeat(32)
        } else {
            "1.2".into()
        }),
    })
    .collect()
}

#[test]
fn all_five_import_types_round_trip_through_the_unified_read_path() {
    use llmlang_spg::unified_imports::{self, Import, ImportType};
    use llmlang_spg::{content_hash, load_record};

    let root = tempfile::tempdir().unwrap();
    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let imports = unified_import_fixtures();
    let mut package = Package::empty(manifest).as_unified_profile().unwrap();
    package.tables.insert(
        "imports".into(),
        unified_imports::to_rows(&imports, true).unwrap(),
    );

    let path = root.path().join("unified");
    save(&path, &package, SaveOptions { write_text_dump: true }).unwrap();

    // The stored manifest carries exactly the three members of the unified
    // shape, with the profile member equal to the language version.
    let stored = fs::read_to_string(path.join("manifest.json")).unwrap();
    assert_eq!(
        stored,
        format!(
            r#"{{"profile":"{}","language_version":"{}","language_component_registry_digest":"{}"}}"#,
            CALLABLE_EFFECTS_LANGUAGE_VERSION,
            CALLABLE_EFFECTS_LANGUAGE_VERSION,
            language_component_registry_digest()
        ) + "\n"
    );

    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
    let loaded = load(&path, versions, LoadOptions::default()).unwrap();
    assert!(loaded.is_unified_profile());
    assert_eq!(loaded, package);
    assert_eq!(loaded.tables["imports"], package.tables["imports"]);

    // The wire bytes of every stored row are the unified record, and the
    // codec round-trips all five import types.
    for import in &imports {
        let raw = import.encode_record().unwrap();
        assert_eq!(Import::decode_record(&raw).unwrap(), *import);
        assert_eq!(Import::decode_record(&raw).unwrap().key(), import.key());
    }

    // Every row resolves through the single-record read path with its
    // (library, type) storage key.
    for (key, row) in &package.tables["imports"] {
        let hash = content_hash(key, row).unwrap();
        let found = load_record(&path, versions, "imports", &hash, None)
            .unwrap()
            .unwrap();
        assert_eq!(found, (key.clone(), row.clone()));
        assert_eq!(ImportType::parse(row["type"].as_str().unwrap()).unwrap().as_str(), key.rsplit(':').next().unwrap());
    }

    // The text dump uses the Protobuf JSON mapping and never carries an
    // excluded field.
    let text = fs::read_to_string(path.join("imports.json")).unwrap();
    assert!(text.contains(r#""type":"native_package""#), "{text}");
    for excluded in ["importHash", "callingConvention", "provider", "abi"] {
        assert!(!text.contains(excluded), "{excluded} leaked: {text}");
    }

    // The stored rows stay canonical: an excluded or unknown column, a key
    // that does not match (library, type), and an unresolved published
    // native_package slot all fail the publication.
    let mutate_first_import = |package: &mut Package, change: &dyn Fn(&mut serde_json::Value)| {
        let row = package.tables.get_mut("imports").unwrap()
            .values_mut().next().unwrap();
        change(row);
    };
    for (name, change) in [
        (
            "excluded-column",
            (&|row: &mut serde_json::Value| {
                row["importHash"] = serde_json::json!("f".repeat(64));
            }) as &dyn Fn(&mut serde_json::Value),
        ),
        (
            "wrong-key",
            (&|row: &mut serde_json::Value| {
                row["library"] = serde_json::json!("other.package");
            }) as &dyn Fn(&mut serde_json::Value),
        ),
        (
            "unresolved-slot",
            (&|row: &mut serde_json::Value| {
                row.as_object_mut().unwrap().remove("version");
            }) as &dyn Fn(&mut serde_json::Value),
        ),
        (
            "unknown-type",
            (&|row: &mut serde_json::Value| {
                row["type"] = serde_json::json!("unknown");
            }) as &dyn Fn(&mut serde_json::Value),
        ),
    ] {
        let mut broken = package.clone();
        mutate_first_import(&mut broken, change);
        let error = save(&root.path().join(name), &broken, SaveOptions::default())
            .unwrap_err()
            .to_string();
        assert!(!error.is_empty());
    }
}

#[test]
fn unified_manifests_reject_the_dependencies_member_even_when_empty() {
    // Rule R-1: a dependencies member, empty or not, is rejected before any
    // table is read.
    let root = tempfile::tempdir().unwrap();
    for (name, dependencies) in [("empty", "{}"), ("filled", r#"{"builtin":"0.4.32"}"#)] {
        let path = root.path().join(format!("deps-{name}"));
        let manifest = format!(
            r#"{{"profile":"{}","language_version":"{}","language_component_registry_digest":"{}","dependencies":{}}}"#,
            CALLABLE_EFFECTS_LANGUAGE_VERSION,
            CALLABLE_EFFECTS_LANGUAGE_VERSION,
            language_component_registry_digest(),
            dependencies
        );
        write_empty_package(&path, &manifest);
        let error = load(
            &path,
            &[CALLABLE_EFFECTS_LANGUAGE_VERSION],
            LoadOptions::default(),
        )
        .unwrap_err()
        .to_string();
        assert!(
            error.contains(
                "carries exactly the profile, language_version and language_component_registry_digest"
            ),
            "{error}"
        );
    }
}

/// A unified package staged with one scalar, one float and one foreign
/// FUNCTIONS row over a shared signature.
fn function_package() -> (llmlang_spg::Package, llmlang_spg::semantic_identity::SemanticFunction) {
    use llmlang_spg::semantic_identity::SemanticFunction;
    use llmlang_spg::unified_imports::{ForeignDeclaration, ImportType};

    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let mut package = Package::empty(manifest).as_unified_profile().unwrap();
    let signature = package
        .stage_function_signature(&serde_json::json!({"parameters": [], "result": "I64"}))
        .unwrap();
    let contract = "cd".repeat(32);
    let scalar = SemanticFunction::new(
        &signature,
        serde_json::json!({"encoding_version":1,"body":{"parameters":[],"result":"i64",
            "statements":[{"kind":"return","value":{"kind":"i64","value":42}}]}}),
        &contract, "", "",
    ).unwrap();
    let mut functions = llmlang_spg::Rows::new();
    functions.insert(scalar.impl_hash.clone(), scalar.to_row().unwrap());

    // The canonical projection reader lowers a float literal form.
    let body = llmlang_spg::canonical_ast::project_float_ir(
        &[],
        llmlang_spg::canonical_ast::BodyType::Float(llmlang_spg::canonical_ast::FloatType::F64),
        &serde_json::json!([[], ["float", "F64", "1"]]),
    ).unwrap();
    let float = SemanticFunction::new(
        &signature,
        serde_json::to_value(llmlang_spg::canonical_ast::AstEnvelope {
            encoding_version: 1, body,
        }).unwrap(),
        &contract, "", "",
    ).unwrap();
    functions.insert(float.impl_hash.clone(), float.to_row().unwrap());

    // The foreign declaration stays inside the canonical AST envelope as its
    // single encoding (owner decision, 2026-12-12).
    let declaration = ForeignDeclaration {
        library: "System".into(),
        kind: ImportType::SharedLibraryOnly,
        symbol: "write".into(),
        calling_convention: "C".into(),
    };
    let foreign = SemanticFunction::new(
        &signature, declaration.canonical_body().unwrap(), &contract, "x86_64", "linux",
    ).unwrap();
    functions.insert(foreign.impl_hash.clone(), foreign.to_row().unwrap());
    package.tables.insert("functions".into(), functions);
    package.tables.insert("imports".into(), llmlang_spg::Rows::new());
    (package, foreign)
}

#[test]
fn unified_function_rows_round_trip_through_the_unified_read_path() {
    use llmlang_spg::{content_hash, load_record};

    let root = tempfile::tempdir().unwrap();
    let (package, foreign) = function_package();
    let path = root.path().join("unified");
    save(&path, &package, SaveOptions { write_text_dump: true }).unwrap();

    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
    let loaded = load(&path, versions, LoadOptions::default()).unwrap();
    assert!(loaded.is_unified_profile());
    assert_eq!(loaded, package);
    assert_eq!(loaded.tables["functions"], package.tables["functions"]);

    // Every row resolves through the single-record read path with its
    // impl_hash storage key.
    for (key, row) in &package.tables["functions"] {
        let hash = content_hash(key, row).unwrap();
        assert_eq!(
            load_record(&path, versions, "functions", &hash, None).unwrap().unwrap(),
            (key.clone(), row.clone()),
        );
    }

    // The text dump uses the Protobuf JSON member names and embeds the body
    // as its document (specification section 5.9); no excluded column leaks.
    let text = fs::read_to_string(path.join("functions.json")).unwrap();
    for member in ["implHash", "functionSignatureHash", "canonicalBody", "bodyHash",
        "providedContractHash", "arch", "os"] {
        assert!(text.contains(&format!(r#""{member}""#)), "{member}: {text}");
    }
    assert!(text.contains(r#""encoding_version":1"#), "{text}");
    for excluded in ["importHash", "import_hash", "cImport", "c_import", "provider"] {
        assert!(!text.contains(excluded), "{excluded} leaked: {text}");
    }
    // The foreign row carries the foreign envelope, not a historical body.
    let foreign_text = &package.tables["functions"][&foreign.impl_hash];
    assert!(foreign_text["canonical_body"]["foreign"]["callingConvention"] == "C");
    assert!(fs::read_to_string(path.join("versions.json")).unwrap() == "[]\n");
}

#[test]
fn unified_function_identity_substitution_fails_closed() {
    let root = tempfile::tempdir().unwrap();
    let (package, foreign) = function_package();
    let scalar_key = package.tables["functions"].iter()
        .find(|(_, row)| row["canonical_body"]["body"]["result"] == "i64")
        .map(|(key, _)| key.clone())
        .unwrap();
    let save_error = |name: &str, broken: &llmlang_spg::Package| {
        save(&root.path().join(name), broken, SaveOptions::default())
            .unwrap_err()
            .to_string()
    };
    let break_row = |package: &mut llmlang_spg::Package, key: &str,
        change: &dyn Fn(&mut serde_json::Value)| {
        change(package.tables.get_mut("functions").unwrap().get_mut(key).unwrap());
    };

    // A substituted BodyHash or a substituted body fails the re-derivation.
    let mut broken = package.clone();
    break_row(&mut broken, &scalar_key, &|row| row["body_hash"] = serde_json::json!("12".repeat(32)));
    let error = save_error("body-hash", &broken);
    assert!(error.contains("identity mismatch"), "{error}");
    let mut broken = package.clone();
    break_row(&mut broken, &scalar_key, &|row| {
        row["canonical_body"]["body"]["statements"][0]["value"]["value"] = serde_json::json!(43);
    });
    let error = save_error("body", &broken);
    assert!(error.contains("identity mismatch"), "{error}");

    // A substituted ImplHash breaks the primary-key identity.
    let mut broken = package.clone();
    break_row(&mut broken, &scalar_key, &|row| row["impl_hash"] = serde_json::json!("12".repeat(32)));
    let error = save_error("impl-hash", &broken);
    assert!(error.contains("row key does not match"), "{error}");

    // Unknown and excluded columns fail the strict row parse.
    for (name, column) in [("import-hash", "importHash"), ("provider", "provider")] {
        let mut broken = package.clone();
        break_row(&mut broken, &scalar_key, &|row| {
            row[column] = serde_json::json!("f".repeat(64));
        });
        let error = save_error(name, &broken);
        assert!(error.contains("unknown field"), "{error}");
    }

    // An unregistered target scope fails the implementation identity.
    let mut broken = package.clone();
    break_row(&mut broken, &scalar_key, &|row| row["arch"] = serde_json::json!("made-up"));
    let error = save_error("target", &broken);
    assert!(error.contains("invalid implementation target scope"), "{error}");

    // A foreign declaration rejects an unsupported convention and a missing
    // convention field with no fallback (U-FN-10).
    let mut broken = package.clone();
    break_row(&mut broken, &foreign.impl_hash, &|row| {
        row["canonical_body"]["foreign"]["callingConvention"] = serde_json::json!("Pascal");
    });
    let error = save_error("convention", &broken);
    assert!(error.contains("unsupported foreign calling convention"), "{error}");
    let mut broken = package.clone();
    break_row(&mut broken, &foreign.impl_hash, &|row| {
        row["canonical_body"]["foreign"].as_object_mut().unwrap()
            .remove("callingConvention");
    });
    let error = save_error("missing-convention", &broken);
    assert!(error.contains("callingConvention"), "{error}");
}

#[test]
fn canonical_projection_envelope_round_trips_through_the_wire() {
    use llmlang_spg::canonical_ast::{decode_body, encode_body, AstEnvelope};
    use llmlang_spg::semantic_identity::SemanticFunction;

    let root = tempfile::tempdir().unwrap();
    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let mut package = Package::empty(manifest).as_unified_profile().unwrap();
    let signature = package
        .stage_function_signature(&serde_json::json!({"parameters": [], "result": "I64"}))
        .unwrap();
    let contract = "cd".repeat(32);
    let body = llmlang_spg::canonical_ast::project_float_ir(
        &[],
        llmlang_spg::canonical_ast::BodyType::Float(llmlang_spg::canonical_ast::FloatType::F64),
        &serde_json::json!([[], ["float", "F64", "1"]]),
    ).unwrap();
    let envelope = serde_json::to_value(AstEnvelope { encoding_version: 1, body: body.clone() })
        .unwrap();
    let function = SemanticFunction::new(&signature, envelope.clone(), &contract, "", "").unwrap();
    let mut functions = llmlang_spg::Rows::new();
    functions.insert(function.impl_hash.clone(), function.to_row().unwrap());
    package.tables.insert("functions".into(), functions);
    package.tables.insert("imports".into(), llmlang_spg::Rows::new());

    let path = root.path().join("unified");
    save(&path, &package, SaveOptions::default()).unwrap();
    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
    let loaded = load(&path, versions, LoadOptions::default()).unwrap();
    assert_eq!(loaded, package);

    // The stored logical row carries the exact envelope document the
    // projection produced.
    let stored = &loaded.tables["functions"][&function.impl_hash];
    assert_eq!(stored["canonical_body"], envelope);
    assert_eq!(stored["body_hash"], serde_json::json!(function.body_hash));

    // The wire envelope bytes decode back to the same document, and the
    // typed projection reader reconstructs the projected body and identity.
    let bytes = encode_body(&stored["canonical_body"]).unwrap();
    assert_eq!(decode_body(&bytes).unwrap(), envelope);
    let decoded = AstEnvelope::decode(&bytes).unwrap();
    assert_eq!(decoded.body, body);
    assert_eq!(decoded.body.body_hash().unwrap(), function.body_hash);
}

#[test]
fn unified_version_rows_round_trip_through_the_unified_read_path() {
    use llmlang_spg::selected_manifest::SelectedManifest;
    use llmlang_spg::{content_hash, load_record};

    let root = tempfile::tempdir().unwrap();
    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let mut package = Package::empty(manifest).as_unified_profile().unwrap();
    package.tables.insert("imports".into(), llmlang_spg::Rows::new());
    let selected = SelectedManifest {
        profile: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        implementations: vec!["ab".repeat(32)],
        interfaces: vec![],
        bindings: vec![], structure_bindings: vec![], imports: vec![],
        exports: vec![], constants: vec![], structures: vec![], static_variables: vec![],
        contract_requests: vec![], roots: vec![],
    };
    let version_hash = selected.version_hash().unwrap();
    package.tables.get_mut("versions").unwrap().insert(
        version_hash.clone(),
        serde_json::json!({
            "version_hash": version_hash,
            "selected_manifest": selected.projection().unwrap(),
        }),
    );

    let path = root.path().join("unified");
    save(&path, &package, SaveOptions { write_text_dump: true }).unwrap();
    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
    let loaded = load(&path, versions, LoadOptions::default()).unwrap();
    assert_eq!(loaded, package);

    // The row resolves through the single-record read path with its
    // version_hash storage key.
    for (key, row) in &package.tables["versions"] {
        let hash = content_hash(key, row).unwrap();
        assert_eq!(
            load_record(&path, versions, "versions", &hash, None).unwrap().unwrap(),
            (key.clone(), row.clone()),
        );
    }

    // The text dump carries the two unified members with the manifest
    // embedded as its document; no historical column leaks.
    let text = fs::read_to_string(path.join("versions.json")).unwrap();
    assert!(text.contains(r#""versionHash""#), "{text}");
    assert!(text.contains(r#""selectedManifest""#), "{text}");
    assert!(text.contains(r#""profile":"2.5.8.1.1""#), "{text}");
    for excluded in ["bindingHash", "binding_hash", "\"version\":\"v\""] {
        assert!(!text.contains(excluded), "{excluded} leaked: {text}");
    }
}

#[test]
fn unified_version_identity_substitution_fails_closed() {
    use llmlang_spg::selected_manifest::SelectedManifest;

    let root = tempfile::tempdir().unwrap();
    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let selected = SelectedManifest {
        profile: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        implementations: vec!["ab".repeat(32)],
        interfaces: vec![],
        bindings: vec![], structure_bindings: vec![], imports: vec![],
        exports: vec![], constants: vec![], structures: vec![], static_variables: vec![],
        contract_requests: vec![], roots: vec![],
    };
    let staged = |selected: &SelectedManifest| {
        let version_hash = selected.version_hash().unwrap();
        (version_hash.clone(), serde_json::json!({
            "version_hash": version_hash,
            "selected_manifest": selected.projection().unwrap(),
        }))
    };
    let save_error = |name: &str, broken: &llmlang_spg::Package| {
        save(&root.path().join(name), broken, SaveOptions::default())
            .unwrap_err()
            .to_string()
    };
    let stage_row = |package: &mut llmlang_spg::Package, key: String, row: serde_json::Value| {
        package.tables.get_mut("versions").unwrap().insert(key, row);
    };

    // A substituted VersionHash fails the primary-key identity.
    let mut broken = Package::empty(manifest.clone()).as_unified_profile().unwrap();
    broken.tables.insert("imports".into(), llmlang_spg::Rows::new());
    let (version_hash, row) = staged(&selected);
    let mut substituted = row.clone();
    substituted["version_hash"] = serde_json::json!("12".repeat(32));
    stage_row(&mut broken, version_hash, substituted);
    let error = save_error("version-hash", &broken);
    assert!(error.contains("row key does not match"), "{error}");

    // Tampered manifest bytes under the carried hash fail the recomputation.
    let (version_hash, _) = staged(&selected);
    let mut tampered = selected.clone();
    tampered.profile = "2.5.9.1.1".into();
    let mut altered = staged(&tampered).1;
    altered["version_hash"] = serde_json::json!(version_hash);
    let mut broken = Package::empty(manifest.clone()).as_unified_profile().unwrap();
    broken.tables.insert("imports".into(), llmlang_spg::Rows::new());
    stage_row(&mut broken, version_hash.clone(), altered);
    let error = save_error("manifest-bytes", &broken);
    assert!(error.contains("does not match the carried manifest"), "{error}");

    // A manifest outside the canonical projection fails the strict schema.
    let (_, row) = staged(&selected);
    let mut extended = row.clone();
    extended["selected_manifest"]["derived"] = serde_json::json!([]);
    let mut broken = Package::empty(manifest.clone()).as_unified_profile().unwrap();
    broken.tables.insert("imports".into(), llmlang_spg::Rows::new());
    stage_row(&mut broken, version_hash.clone(), extended);
    let error = save_error("unknown-member", &broken);
    assert!(error.contains("unknown field"), "{error}");

    // A selected profile other than the package manifest's language version
    // fails the profile equality (U-VER-4).
    let mut mismatched = selected.clone();
    mismatched.profile = "0.1.0.0.0".into();
    let (version_hash, row) = staged(&mismatched);
    let mut broken = Package::empty(manifest).as_unified_profile().unwrap();
    broken.tables.insert("imports".into(), llmlang_spg::Rows::new());
    stage_row(&mut broken, version_hash, row);
    let error = save_error("profile-mismatch", &broken);
    assert!(error.contains("does not match the package manifest"), "{error}");
}
