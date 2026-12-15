//! Profile identification and discrimination tests (plan item 024).
//!
//! The repository profiles are identified from the manifest members alone:
//! a `profile` member equal to the manifest's `language_version` selects the
//! unified profile, a registered historical name selects the historical
//! reader, and anything else is rejected. No test inspects a table set or a
//! record shape to name a profile.

use llmlang_spg::{
    language_component_registry_digest, load, save, LoadOptions, Manifest, Package, SaveOptions,
    CALLABLE_EFFECTS_LANGUAGE_VERSION, EXACT_LAYOUTS_LANGUAGE_VERSION,
    SUPPORTED_LANGUAGE_VERSIONS, TABLES,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const DUMP_MAGIC: &[u8] = b"LLSPG\x0b\r\n";

fn unified_tables() -> Vec<&'static str> {
    let mut tables: Vec<_> = TABLES.to_vec();
    tables.push("imports");
    // The unified profile carries the closed 17-table set (T-1).
    tables.push("static_variables");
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
fn unified_registration_builds_the_complete_table_set() {
    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let package = Package::empty(manifest).as_unified_profile().unwrap();
    assert_eq!(package.tables.len(), unified_tables().len());
    for table in unified_tables() {
        assert!(package.tables.contains_key(table), "{table} is missing");
    }
}

#[test]
fn omitting_any_required_unified_table_fails_before_publication() {
    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let root = tempfile::tempdir().unwrap();
    for table in unified_tables() {
        let mut package = Package::empty(manifest.clone()).as_unified_profile().unwrap();
        package.tables.remove(table).unwrap();
        let path = root.path().join(format!("missing-{table}"));
        let error = save(&path, &package, SaveOptions::default()).unwrap_err().to_string();
        assert!(
            error.contains("exactly the unified profile tables"),
            "{table}: {error}"
        );
        // The failure happens before staging, so nothing is published.
        assert!(!path.exists(), "{table} was published anyway");
    }
}

#[test]
fn complete_package_with_an_empty_imports_table_round_trips() {
    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let root = tempfile::tempdir().unwrap();
    let package = Package::empty(manifest).as_unified_profile().unwrap();
    let path = root.path().join("unified-empty-imports");
    save(&path, &package, SaveOptions::default()).unwrap();

    // An unused table still has an empty dump and index.
    for table in unified_tables() {
        assert_eq!(
            fs::read(path.join(format!("{table}.dump"))).unwrap(),
            DUMP_MAGIC,
            "{table} dump"
        );
        assert_eq!(
            fs::read_to_string(path.join(format!("{table}.index.json"))).unwrap(),
            "{}\n",
            "{table} index"
        );
    }
    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
    let loaded = load(&path, versions, LoadOptions::default()).unwrap();
    assert!(loaded.is_unified_profile());
    assert_eq!(loaded, package);
    assert_eq!(loaded.tables["imports"], package.tables["imports"]);
}

#[test]
fn empty_unified_package_builds_the_graph() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("unified");
    write_empty_package(&path, &unified_manifest(CALLABLE_EFFECTS_LANGUAGE_VERSION));
    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];

    let package = load(&path, versions, LoadOptions::default()).unwrap();
    assert!(package.is_unified_profile());

    // Graph admission (plan items 034+): the closed 17-table set of an
    // empty package resolves with no members and no declared slots.
    let graph = llmlang_spg::Graph::from_package(&package).unwrap();
    assert!(graph.unified_imports().is_empty());
    assert_eq!(graph.objects().count(), 0);
    let loaded = llmlang_spg::load_graph(&path, versions, Default::default()).unwrap();
    assert_eq!(loaded.objects().count(), 0);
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

/// A unified package whose only FUNCTIONS row is a foreign declaration over
/// the given IMPORTS rows, for the exact-pair resolution tests of plan item
/// 047 (U-FN-10).
fn foreign_admission_package(
    imports: &[llmlang_spg::unified_imports::Import],
) -> (
    llmlang_spg::Package,
    llmlang_spg::semantic_identity::SemanticFunction,
    llmlang_spg::unified_imports::ForeignDeclaration,
) {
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
    let declaration = ForeignDeclaration {
        library: "libc".into(),
        kind: ImportType::SharedLibraryOnly,
        symbol: "write".into(),
        calling_convention: "C".into(),
    };
    let foreign = SemanticFunction::new(
        &signature,
        declaration.canonical_body().unwrap(),
        &"cd".repeat(32),
        "x86_64",
        "linux",
    )
    .unwrap();
    let mut functions = llmlang_spg::Rows::new();
    functions.insert(foreign.impl_hash.clone(), foreign.to_row().unwrap());
    package.tables.insert("functions".into(), functions);
    package.tables.get_mut("contracts").unwrap().insert(
        "cd".repeat(32),
        serde_json::json!({
            "contract_hash": "cd".repeat(32), "contract_kind": "function",
            "state_signature": null, "user_request_texts": [], "review_records": [],
        }),
    );
    package.tables.insert(
        "imports".into(),
        llmlang_spg::unified_imports::to_rows(imports, true).unwrap(),
    );
    (package, foreign, declaration)
}

#[test]
fn unified_foreign_declaration_resolves_the_exact_pair_through_graph_admission() {
    use llmlang_spg::unified_imports::{Import, ImportType};
    use llmlang_spg::Relation;

    // The exact slot beside a same-library decoy with another policy and a
    // native-package slot: only the exact `(library, type)` pair may satisfy
    // the declaration.
    let imports = vec![
        Import {
            library: "libc".into(),
            kind: ImportType::StaticLibraryOnly,
            version: Some("1.0".into()),
        },
        Import {
            library: "libc".into(),
            kind: ImportType::SharedLibraryOnly,
            version: Some("2.3.4".into()),
        },
        Import {
            library: "org.provider".into(),
            kind: ImportType::NativePackage,
            version: Some("ab".repeat(32)),
        },
    ];
    let (package, foreign, declaration) = foreign_admission_package(&imports);

    // The stored foreign envelope names the `(library, type)` pair and
    // carries no importHash (the historical provider address).
    let row = &package.tables["functions"][&foreign.impl_hash];
    assert_eq!(row["canonical_body"]["foreign"]["library"], "libc");
    assert_eq!(row["canonical_body"]["foreign"]["type"], "shared_library_only");
    assert!(row["canonical_body"].get("import_hash").is_none());
    assert!(row.get("c_import").is_none());
    assert!(row.get("import_hash").is_none());

    // The caller-side resolver returns the exact declared row with no
    // cross-policy substitution and no version fallback.
    let resolved = declaration.resolve(&imports).unwrap();
    assert_eq!(
        (resolved.library.as_str(), resolved.kind),
        ("libc", ImportType::SharedLibraryOnly)
    );
    assert_eq!(resolved.version.as_deref(), Some("2.3.4"));

    // Graph admission links the foreign pin to the importing package's own
    // IMPORTS row through the exact composite key.
    let graph = llmlang_spg::Graph::from_named_package(&package, Some("example.pkg")).unwrap();
    let foreign_node = graph.get("functions", &[&foreign.impl_hash]).unwrap();
    let (relation, target) = foreign_node
        .outgoing()
        .find(|(relation, _)| *relation == Relation::Import)
        .expect("foreign declaration import pin");
    assert_eq!(relation, Relation::Import);
    assert_eq!(target.object().table, "imports");
    assert_eq!(target.object().storage_key, "libc:shared_library_only");
    assert!(graph.unified_imports().iter().any(|import| {
        import.library == "libc"
            && import.kind == ImportType::SharedLibraryOnly
            && import.version.as_deref() == Some("2.3.4")
    }));
}

#[test]
fn unified_foreign_declaration_rejects_native_package_and_undeclared_slots() {
    use llmlang_spg::unified_imports::{ForeignDeclaration, Import, ImportType};

    // A foreign declaration may not reference a native_package row: the
    // strict body encoding rejects it before any identity is computed.
    let wrong = ForeignDeclaration {
        library: "org.provider".into(),
        kind: ImportType::NativePackage,
        symbol: "write".into(),
        calling_convention: "C".into(),
    };
    let error = wrong.canonical_body().unwrap_err().to_string();
    assert!(error.contains("foreign declaration requires a native library import"), "{error}");

    // A tampered stored row re-derives its identity through the same strict
    // encoding at graph admission, so the native-package reference fails
    // closed even when the package declares the matching native_package slot.
    let imports = vec![Import {
        library: "org.provider".into(),
        kind: ImportType::NativePackage,
        version: Some("ab".repeat(32)),
    }];
    let (mut package, foreign, _declaration) = foreign_admission_package(&imports);
    let row = package
        .tables
        .get_mut("functions")
        .unwrap()
        .get_mut(&foreign.impl_hash)
        .unwrap();
    row["canonical_body"]["foreign"]["type"] = serde_json::json!("native_package");
    let error = llmlang_spg::Graph::from_named_package(&package, Some("example.pkg"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("foreign declaration requires a native library import"), "{error}");

    // A same-library slot with another policy never substitutes: the exact
    // missing pair fails closed, naming the composite key.
    let imports = vec![Import {
        library: "libc".into(),
        kind: ImportType::StaticLibraryOnly,
        version: Some("1.0".into()),
    }];
    let (package, _foreign, declaration) = foreign_admission_package(&imports);
    let error = declaration.resolve(&imports).unwrap_err().to_string();
    assert!(error.contains("missing reachable import"), "{error}");
    let error = llmlang_spg::Graph::from_named_package(&package, Some("example.pkg"))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("missing Import target imports[libc:shared_library_only]"),
        "{error}"
    );

    // A completely absent library fails the same way.
    let (package, _foreign, declaration) = foreign_admission_package(&[]);
    let error = declaration.resolve(&[]).unwrap_err().to_string();
    assert!(error.contains("missing reachable import"), "{error}");
    let error = llmlang_spg::Graph::from_named_package(&package, Some("example.pkg"))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("missing Import target imports[libc:shared_library_only]"),
        "{error}"
    );
}

#[test]
fn unified_native_candidates_exclude_ineligible_artifacts_before_linkage_selection() {
    use llmlang_spg::native_candidates::{
        eligible_candidates, ArtifactForm, ArtifactProvenance, NativeArtifact,
    };
    use llmlang_spg::unified_imports::{ForeignDeclaration, Import, ImportType, Linkage};

    let imports = vec![
        Import {
            library: "libc".into(),
            kind: ImportType::SharedLibraryOnly,
            version: Some("2.3.4".into()),
        },
        Import {
            library: "libc".into(),
            kind: ImportType::StaticLibraryOnly,
            version: Some("1.0".into()),
        },
    ];
    // 047: the foreign declaration resolves the exact `(library, type)` slot
    // with no cross-policy substitution; 048 starts from that exact row.
    let declaration = ForeignDeclaration {
        library: "libc".into(),
        kind: ImportType::SharedLibraryOnly,
        symbol: "write".into(),
        calling_convention: "C".into(),
    };
    let slot = declaration.resolve(&imports).unwrap();
    assert_eq!(slot.version.as_deref(), Some("2.3.4"));

    // Mixed environment: a macOS provider, the other policy's archive, a
    // wrong-version report, and one eligible staged shared library.
    let available = vec![
        NativeArtifact {
            library: "libc".into(),
            abi: llmlang_spg::MACOS_AARCH64_C_ABI.into(),
            form: ArtifactForm::SharedLibrary,
            provenance: ArtifactProvenance::System,
            version: Some("2.3.4".into()),
            identity: "sdk-dylib".into(),
        },
        NativeArtifact {
            library: "libc".into(),
            abi: llmlang_spg::LINUX_X86_64_C_ABI.into(),
            form: ArtifactForm::StaticArchive,
            provenance: ArtifactProvenance::Staged,
            version: Some("1.0".into()),
            identity: "staged-archive".into(),
        },
        NativeArtifact {
            library: "libc".into(),
            abi: llmlang_spg::LINUX_X86_64_C_ABI.into(),
            form: ArtifactForm::SharedLibrary,
            provenance: ArtifactProvenance::Staged,
            version: Some("2.3.4".into()),
            identity: "staged-dylib".into(),
        },
        NativeArtifact {
            library: "libc".into(),
            abi: llmlang_spg::LINUX_X86_64_C_ABI.into(),
            form: ArtifactForm::SharedLibrary,
            provenance: ArtifactProvenance::Staged,
            version: Some("9.9".into()),
            identity: "wrong-version-dylib".into(),
        },
    ];
    let candidates = eligible_candidates(slot, llmlang_spg::LINUX_X86_64_C_ABI, &available).unwrap();
    let identities: Vec<_> = candidates.candidates.iter().map(|c| c.identity.as_str()).collect();
    assert_eq!(identities, ["staged-dylib"]);
    assert!(candidates.shared_available());
    assert!(!candidates.static_available());
    assert_eq!(candidates.select_linkage().unwrap(), Linkage::Shared);

    // The static-library slot resolves independently against the same
    // environment: only the exact slot's own version- and target-compatible
    // archive survives.
    let static_declaration = ForeignDeclaration {
        library: "libc".into(),
        kind: ImportType::StaticLibraryOnly,
        symbol: "open".into(),
        calling_convention: "C".into(),
    };
    let static_slot = static_declaration.resolve(&imports).unwrap();
    let candidates = eligible_candidates(static_slot, llmlang_spg::LINUX_X86_64_C_ABI, &available).unwrap();
    let identities: Vec<_> = candidates.candidates.iter().map(|c| c.identity.as_str()).collect();
    assert_eq!(identities, ["staged-archive"]);
    assert_eq!(candidates.select_linkage().unwrap(), Linkage::Static);
}

#[test]
fn unified_linkage_matrix_resolves_every_combination_through_the_production_chain() {
    use llmlang_spg::native_candidates::{
        resolve_import_slot, ArtifactForm, ArtifactProvenance, NativeArtifact, ResolvedImport,
    };
    use llmlang_spg::unified_imports::{Import, ImportType, Linkage};

    const LINUX: &str = llmlang_spg::LINUX_X86_64_C_ABI;

    fn artifact(form: ArtifactForm) -> NativeArtifact {
        NativeArtifact {
            library: "libc".into(),
            abi: LINUX.into(),
            form,
            provenance: ArtifactProvenance::Staged,
            version: Some("1.0".into()),
            identity: match form {
                ArtifactForm::SharedLibrary => "libc-shared".into(),
                ArtifactForm::StaticArchive => "libc-static".into(),
            },
        }
    }

    fn slot(kind: ImportType) -> Import {
        Import { library: "libc".into(), kind, version: None }
    }

    let shared_env = vec![artifact(ArtifactForm::SharedLibrary)];
    let static_env = vec![artifact(ArtifactForm::StaticArchive)];
    let both_env = vec![artifact(ArtifactForm::SharedLibrary), artifact(ArtifactForm::StaticArchive)];
    let neither_env: Vec<NativeArtifact> = vec![];
    let environments = [
        (&shared_env, "shared only"),
        (&static_env, "static only"),
        (&both_env, "both"),
        (&neither_env, "neither"),
    ];

    // Every cell of the ADR-073 linkage matrix resolves through the
    // production chain (candidate eligibility, then linkage selection over
    // that availability alone).
    for (kind, expected) in [
        (ImportType::SharedLibraryOnly, [Some(Linkage::Shared), None, Some(Linkage::Shared), None]),
        (ImportType::SharedLibraryFirst, [Some(Linkage::Shared), Some(Linkage::Static), Some(Linkage::Shared), None]),
        (ImportType::StaticLibraryOnly, [None, Some(Linkage::Static), Some(Linkage::Static), None]),
        (ImportType::StaticLibraryFirst, [Some(Linkage::Shared), Some(Linkage::Static), Some(Linkage::Static), None]),
    ] {
        for ((available, name), expected) in environments.into_iter().zip(expected) {
            let resolved = resolve_import_slot(&slot(kind), LINUX, available);
            match expected {
                Some(linkage) => match resolved.unwrap() {
                    ResolvedImport::Native { candidates, linkage: selected } => {
                        assert_eq!(selected, linkage, "{kind:?} over {name}");
                        assert_eq!(candidates.kind, kind);
                        assert_eq!(candidates.abi, LINUX);
                    }
                    other => panic!("unexpected package resolution for {kind:?}: {other:?}"),
                },
                None => {
                    let error = resolved.unwrap_err().to_string();
                    assert!(error.contains("libc"), "{error}");
                }
            }
        }
    }

    // The documented fallback: shared_library_first with a static-only
    // candidate selects static; the same environment refuses
    // shared_library_only.
    let resolved = resolve_import_slot(&slot(ImportType::SharedLibraryFirst), LINUX, &static_env).unwrap();
    match resolved {
        ResolvedImport::Native { candidates, linkage } => {
            assert_eq!(linkage, Linkage::Static);
            assert_eq!(candidates.candidates.len(), 1);
            assert_eq!(candidates.candidates[0].identity, "libc-static");
        }
        other => panic!("unexpected resolution: {other:?}"),
    }
    let error = resolve_import_slot(&slot(ImportType::SharedLibraryOnly), LINUX, &static_env)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("no eligible native linkage for libc:shared_library_only on linux-x86_64-sysv"),
        "{error}"
    );

    // A native_package slot resolves through its provider package pin and
    // ignores the artifact environment entirely; an unselected pin fails
    // closed before any artifact work.
    let pin = "ab".repeat(32);
    for (available, _name) in environments {
        let row = Import { library: "builtin".into(), kind: ImportType::NativePackage, version: Some(pin.clone()) };
        match resolve_import_slot(&row, LINUX, available).unwrap() {
            ResolvedImport::Package { library, version } => {
                assert_eq!(library, "builtin");
                assert_eq!(version, pin);
            }
            other => panic!("unexpected native resolution: {other:?}"),
        }
        let unselected = Import { library: "builtin".into(), kind: ImportType::NativePackage, version: None };
        assert!(resolve_import_slot(&unselected, LINUX, available).is_err());
    }

    // The whole-table resolution keys every declared slot deterministically
    // and resolves the package pin without artifact work.
    let imports = vec![
        Import { library: "builtin".into(), kind: ImportType::NativePackage, version: Some(pin.clone()) },
        slot(ImportType::SharedLibraryFirst),
    ];
    let resolved = llmlang_spg::native_candidates::resolve_imports(&imports, LINUX, &both_env).unwrap();
    assert_eq!(resolved.len(), 2);
    assert_eq!(
        resolved["builtin:native_package"],
        ResolvedImport::Package { library: "builtin".into(), version: pin }
    );
    match &resolved["libc:shared_library_first"] {
        ResolvedImport::Native { linkage, .. } => assert_eq!(*linkage, Linkage::Shared),
        other => panic!("unexpected resolution: {other:?}"),
    }
}

#[test]
fn unified_artifact_selection_is_reproducible_and_refuses_post_selection_fallback() {
    use llmlang_spg::native_candidates::{
        eligible_candidates, ArtifactForm, ArtifactProvenance, NativeArtifact,
    };
    use llmlang_spg::unified_imports::{Import, ImportType, Linkage};

    const MACOS: &str = llmlang_spg::MACOS_AARCH64_C_ABI;

    fn artifact(
        form: ArtifactForm, provenance: ArtifactProvenance, version: &str, identity: &str,
    ) -> NativeArtifact {
        NativeArtifact {
            library: "libc".into(),
            abi: MACOS.into(),
            form,
            provenance,
            version: Some(version.into()),
            identity: identity.into(),
        }
    }

    fn slot(kind: ImportType) -> Import {
        Import { library: "libc".into(), kind, version: None }
    }

    let available = vec![
        artifact(ArtifactForm::SharedLibrary, ArtifactProvenance::Staged, "1.0", "libc-shared-a"),
        artifact(ArtifactForm::SharedLibrary, ArtifactProvenance::System, "2.0", "libc-shared-system"),
        artifact(ArtifactForm::SharedLibrary, ArtifactProvenance::Staged, "2.0", "libc-shared-staged"),
        artifact(ArtifactForm::StaticArchive, ArtifactProvenance::Staged, "1.0", "libc-static"),
    ];
    let eligible = eligible_candidates(&slot(ImportType::SharedLibraryFirst), MACOS, &available).unwrap();

    // The deterministic choice is reproducible: the same candidate set
    // selects the same artifact in repeated calls, and a reordered
    // environment report selects the same artifact again. The fixed order is
    // the greatest reported version, then staged over system, then the
    // greatest artifact identity.
    let chosen = eligible.select_artifact(Linkage::Shared).unwrap();
    assert_eq!(chosen.identity, "libc-shared-staged");
    for _ in 0..2 {
        assert_eq!(eligible.select_artifact(Linkage::Shared).unwrap(), chosen);
    }
    let mut reordered = available.clone();
    reordered.reverse();
    let eligible = eligible_candidates(&slot(ImportType::SharedLibraryFirst), MACOS, &reordered).unwrap();
    assert_eq!(eligible.select_artifact(Linkage::Shared).unwrap(), chosen);

    // The greatest reported version wins over provenance and identity; the
    // comparison is byte-wise with no semantic version interpretation.
    let newer = vec![
        artifact(ArtifactForm::SharedLibrary, ArtifactProvenance::Staged, "1.0", "libc-shared-a"),
        artifact(ArtifactForm::SharedLibrary, ArtifactProvenance::System, "9.9", "libc-shared-z"),
    ];
    let eligible = eligible_candidates(&slot(ImportType::SharedLibraryOnly), MACOS, &newer).unwrap();
    assert_eq!(eligible.select_artifact(Linkage::Shared).unwrap().identity, "libc-shared-z");

    // A failed mandatory post-selection validation of the selected artifact
    // blocks the build: the validator accepts every other candidate, so a
    // retry with the second shared candidate or a fallback to the static
    // form would succeed — the resolution still fails.
    let eligible = eligible_candidates(&slot(ImportType::SharedLibraryFirst), MACOS, &available).unwrap();
    let error = eligible
        .resolve_artifact(|artifact| {
            if artifact.identity == "libc-shared-staged" {
                Err(llmlang_spg::Error::Invalid("machine validation rejected the selected artifact".into()))
            } else {
                Ok(())
            }
        })
        .unwrap_err()
        .to_string();
    assert!(error.contains("machine validation rejected the selected artifact"), "{error}");

    // A passing validation resolves the selected artifact with its actual
    // linkage for the build receipt.
    let resolved = eligible.resolve_artifact(|artifact| {
        assert_eq!(artifact.identity, "libc-shared-staged");
        Ok(())
    }).unwrap();
    assert_eq!(resolved.linkage, Linkage::Shared);
    assert_eq!(resolved.artifact.identity, "libc-shared-staged");
    assert_eq!(resolved.artifact.provenance, ArtifactProvenance::Staged);
    assert_eq!(resolved.artifact.version.as_deref(), Some("2.0"));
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
        implementations: vec![],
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

#[test]
fn unified_static_variable_rows_round_trip_through_the_unified_read_path() {
    use llmlang_spg::semantic_identity::static_variable_hash;
    use llmlang_spg::{content_hash, load_record};

    let root = tempfile::tempdir().unwrap();
    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    };
    // The owning package name is an explicit admission input (U-SV-5); the
    // test supplies one so the rows carry real U-SV-2 identities.
    let static_hash = |name: &str, initializer: &str| {
        static_variable_hash(
            "example.pkg",
            CALLABLE_EFFECTS_LANGUAGE_VERSION,
            &language_component_registry_digest(),
            name,
            &"cd".repeat(32),
            initializer,
        )
        .unwrap()
    };
    let mut statics = llmlang_spg::Rows::new();
    for (name, initializer) in [
        ("counter", "Pair { first: 0, second: 0 }"),
        ("total", "Pair { first: 0, second: 7 }"),
    ] {
        let hash = static_hash(name, initializer);
        statics.insert(
            hash.clone(),
            serde_json::json!({
                "static_variable_hash": hash, "name": name,
                "struct_impl_hash": "cd".repeat(32),
                "canonical_initializer": initializer,
            }),
        );
    }
    let mut package = Package::empty(manifest).as_unified_profile().unwrap();
    package.tables.insert("static_variables".into(), statics);

    let path = root.path().join("unified");
    save(&path, &package, SaveOptions { write_text_dump: true }).unwrap();

    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
    let loaded = load(&path, versions, LoadOptions::default()).unwrap();
    assert!(loaded.is_unified_profile());
    assert_eq!(loaded, package);

    // Every row resolves through the single-record read path with its
    // static_variable_hash storage key.
    for (key, row) in &package.tables["static_variables"] {
        let hash = content_hash(key, row).unwrap();
        assert_eq!(
            load_record(&path, versions, "static_variables", &hash, None)
                .unwrap()
                .unwrap(),
            (key.clone(), row.clone()),
        );
    }

    // The text dump carries the lower camelCase members of specification
    // section 5.9.
    let text = fs::read_to_string(path.join("static_variables.json")).unwrap();
    for member in ["staticVariableHash", "name", "structImplHash", "canonicalInitializer"] {
        assert!(text.contains(&format!(r#""{member}""#)), "{member}: {text}");
    }
    assert!(!text.contains("versionHash"), "no version stamp leaks: {text}");

    // The strict row rules (U-SV-1): a wrong primary key, an unknown or
    // missing column, a non-ASCII or non-identifier name, a non-ASCII or
    // empty initializer, a digest column outside the repository spelling
    // and a duplicate name all fail the publication.
    let mutate_first = |package: &mut Package, change: &dyn Fn(&mut serde_json::Value)| {
        let row = package
            .tables
            .get_mut("static_variables")
            .unwrap()
            .values_mut()
            .next()
            .unwrap();
        change(row);
    };
    for (name, change) in [
        (
            "wrong-key",
            (&|row: &mut serde_json::Value| {
                row["static_variable_hash"] = serde_json::json!("12".repeat(32));
            }) as &dyn Fn(&mut serde_json::Value),
        ),
        (
            "unknown-column",
            (&|row: &mut serde_json::Value| {
                row["version_hash"] = serde_json::json!("12".repeat(32));
            }) as &dyn Fn(&mut serde_json::Value),
        ),
        (
            "missing-column",
            (&|row: &mut serde_json::Value| {
                row.as_object_mut().unwrap().remove("canonical_initializer");
            }) as &dyn Fn(&mut serde_json::Value),
        ),
        (
            "non-ascii-name",
            (&|row: &mut serde_json::Value| {
                row["name"] = serde_json::json!("zähler");
            }) as &dyn Fn(&mut serde_json::Value),
        ),
        (
            "non-identifier-name",
            (&|row: &mut serde_json::Value| {
                row["name"] = serde_json::json!("9lives");
            }) as &dyn Fn(&mut serde_json::Value),
        ),
        (
            "non-ascii-initializer",
            (&|row: &mut serde_json::Value| {
                row["canonical_initializer"] = serde_json::json!("Pair { first: 0, second: zéro }");
            }) as &dyn Fn(&mut serde_json::Value),
        ),
        (
            "empty-initializer",
            (&|row: &mut serde_json::Value| {
                row["canonical_initializer"] = serde_json::json!("");
            }) as &dyn Fn(&mut serde_json::Value),
        ),
        (
            "bad-structure-hash",
            (&|row: &mut serde_json::Value| {
                row["struct_impl_hash"] = serde_json::json!("not-a-hash");
            }) as &dyn Fn(&mut serde_json::Value),
        ),
    ] {
        let mut broken = package.clone();
        mutate_first(&mut broken, change);
        let error = save(&root.path().join(name), &broken, SaveOptions::default())
            .unwrap_err()
            .to_string();
        assert!(!error.is_empty(), "{name}");
    }

    // The name is unique in the owning package (U-SV-1). The twin row is a
    // self-consistent row (key, hash and initializer agree) that reuses the
    // name of the first row.
    let mut duplicated = package.clone();
    let (twin_key, twin_row) = {
        let rows = duplicated.tables.get("static_variables").unwrap();
        let (_, row) = rows.iter().next().unwrap();
        let name = row["name"].as_str().unwrap().to_owned();
        let initializer = "Pair { first: 1, second: 1 }";
        let hash = static_hash(&name, initializer);
        (
            hash.clone(),
            serde_json::json!({
                "static_variable_hash": hash, "name": name,
                "struct_impl_hash": "cd".repeat(32),
                "canonical_initializer": initializer,
            }),
        )
    };
    duplicated
        .tables
        .get_mut("static_variables")
        .unwrap()
        .insert(twin_key, twin_row);
    let error = save(&root.path().join("duplicate-name"), &duplicated, SaveOptions::default())
        .unwrap_err()
        .to_string();
    assert!(error.contains("duplicate static variable name"), "{error}");
}

/// A unified package staged with rows in every one of the 17 tables of the
/// closed profile set: the unified imports, interfaces, functions, versions and static
/// variables plus all historical tables through their unchanged encodings.
fn complete_unified_package() -> llmlang_spg::Package {
    use llmlang_spg::constant::{self, Declaration};
    use llmlang_spg::semantic_identity::SemanticFunction;
    use llmlang_spg::selected_manifest::SelectedManifest;
    use llmlang_spg::structure_layout::{exact_declaration_row, ExactLayout, TargetAbiProfile};
    use llmlang_spg::unified_imports::{ForeignDeclaration, Import, ImportType};

    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let mut package = Package::empty(manifest).as_unified_profile().unwrap();

    // Signatures, functions and a contract for the identity chain.
    let signature = package
        .stage_function_signature(&serde_json::json!({"parameters": [], "result": "I64"}))
        .unwrap();
    let contract = "aa".repeat(32);
    let interface = llmlang_spg::semantic_identity::interface_hash("example.I", &contract, &signature).unwrap();
    let scalar = SemanticFunction::new(
        &signature,
        serde_json::json!({"encoding_version":1,"body":{"parameters":[],"result":"i64",
            "statements":[{"kind":"return","value":{"kind":"i64","value":42}}]}}),
        &contract, "", "",
    )
    .unwrap();
    let declaration = ForeignDeclaration {
        library: "exact.shared_library_only".into(),
        kind: ImportType::SharedLibraryOnly,
        symbol: "write".into(),
        calling_convention: "C".into(),
    };
    let foreign = SemanticFunction::new(
        &signature,
        declaration.canonical_body().unwrap(),
        &contract, "x86_64", "linux",
    )
    .unwrap();
    let mut functions = llmlang_spg::Rows::new();
    functions.insert(scalar.impl_hash.clone(), scalar.to_row().unwrap());
    functions.insert(foreign.impl_hash.clone(), foreign.to_row().unwrap());
    package.tables.insert("functions".into(), functions);

    // The exact structure family carries its own messages under the
    // unified profile (specification section 4.7).
    let structure_declaration: llmlang_spg::structure::Declaration =
        serde_json::from_value(serde_json::json!({
            "name": "example.Address", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "family", "type": "U16"}, {"name": "port", "type": "U16"}],
        }))
        .unwrap();
    let structure_row =
        exact_declaration_row(&structure_declaration, |_| unreachable!()).unwrap();
    let structure = structure_row["struct_impl_hash"].as_str().unwrap().to_owned();
    let target_abi_profile = TargetAbiProfile {
        abi: llmlang_spg::LINUX_X86_64_C_ABI.into(),
        version: 1,
    };
    let layout = ExactLayout::derive_record(
        &structure,
        &structure_declaration,
        target_abi_profile.clone(),
        serde_json::from_value(serde_json::json!({})).unwrap(),
        |_| None,
    )
    .unwrap();
    let type_hash = layout.type_hash().unwrap();
    package
        .tables
        .get_mut("structures")
        .unwrap()
        .insert(structure.clone(), structure_row);
    package
        .tables
        .get_mut("structure_layouts")
        .unwrap()
        .insert(
            layout.layout_hash().to_owned(),
            serde_json::to_value(&layout).unwrap(),
        );
    package
        .tables
        .get_mut("structure_types")
        .unwrap()
        .insert(
            type_hash.clone(),
            serde_json::json!({
                "type_hash": type_hash, "layout_hash": layout.layout_hash(),
            }),
        );

    // Static variables with real U-SV-2 identities over the structure row.
    let static_hash = |name: &str, initializer: &str| {
        llmlang_spg::semantic_identity::static_variable_hash(
            "example.pkg",
            CALLABLE_EFFECTS_LANGUAGE_VERSION,
            &language_component_registry_digest(),
            name,
            &structure,
            initializer,
        )
        .unwrap()
    };
    let mut statics = llmlang_spg::Rows::new();
    let mut static_hashes = Vec::new();
    for (name, initializer) in [
        ("address", "Address { family: 0, port: 0 }"),
        ("backup", "Address { family: 10, port: 1 }"),
    ] {
        let hash = static_hash(name, initializer);
        static_hashes.push(hash.clone());
        statics.insert(
            hash.clone(),
            serde_json::json!({
                "static_variable_hash": hash, "name": name,
                "struct_impl_hash": structure,
                "canonical_initializer": initializer,
            }),
        );
    }
    package.tables.insert("static_variables".into(), statics);

    // Historical tables through their unchanged encodings.
    let constant_row = constant::row(
        "example.LIMIT",
        &Declaration::Literal { kind: "U64".into(), value: serde_json::json!("7") },
    )
    .unwrap();
    let constant_hash = constant_row["constant_hash"].as_str().unwrap().to_owned();
    package
        .tables
        .get_mut("constants")
        .unwrap()
        .insert(constant_hash.clone(), constant_row);
    package
        .tables
        .get_mut("contracts")
        .unwrap()
        .insert(
            contract.clone(),
            serde_json::json!({
                "contract_hash": contract, "contract_kind": "function",
                "user_request_texts": [], "review_records": [],
            }),
        );
    let rule_hash = "bb".repeat(32);
    package
        .tables
        .get_mut("contract_rules")
        .unwrap()
        .insert(
            format!("{contract}:{rule_hash}"),
            serde_json::json!({
                "contract_hash": contract, "rule_hash": rule_hash,
                "kind": "requires", "predicate": true,
            }),
        );
    package
        .tables
        .get_mut("interfaces")
        .unwrap()
        .insert(
            interface.clone(),
            serde_json::json!({
                "interface_hash": interface, "name": "example.I",
                "public_contract_hash": contract, "function_signature_hash": signature,
            }),
        );
    let obligation_hash = "ee".repeat(32);
    package
        .tables
        .get_mut("verification_obligations")
        .unwrap()
        .insert(
            obligation_hash.clone(),
            serde_json::json!({
                "obligation_hash": obligation_hash, "kind": "contract",
                "caller_impl_hash": scalar.impl_hash,
                "verification_context_hash": "ff".repeat(32),
            }),
        );
    package
        .tables
        .get_mut("verification_runs")
        .unwrap()
        .insert(
            "run-1".into(),
            serde_json::json!({
                "run_id": "run-1", "obligation_hash": obligation_hash,
                "status": "passed", "toolchain_digest": "aa".repeat(32),
                "checked_at": "2026-12-14T00:00:00Z",
            }),
        );

    // Imports with their selected versions.
    let imports: Vec<Import> = [
        (ImportType::NativePackage, "ab".repeat(32)),
        (ImportType::SharedLibraryOnly, "1.2".into()),
        (ImportType::SharedLibraryFirst, "2.1".into()),
        (ImportType::StaticLibraryOnly, "1.0".into()),
        (ImportType::StaticLibraryFirst, "0.9".into()),
    ]
    .into_iter()
    .map(|(kind, version)| Import {
        library: format!("exact.{}", kind.as_str()),
        kind,
        version: Some(version),
    })
    .collect();
    package
        .tables
        .insert("imports".into(), llmlang_spg::unified_imports::to_rows(&imports, true).unwrap());

    // The selected manifest closes over every selection, including the
    // static variables (U-SV-3), and stamps the version-keyed tables.
    let selected = SelectedManifest {
        profile: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        implementations: vec![scalar.impl_hash.clone()],
        interfaces: vec![interface.clone()],
        bindings: vec![llmlang_spg::selected_manifest::FunctionBinding {
            interface_hash: interface.clone(),
            impl_hash: scalar.impl_hash.clone(),
            arch: String::new(),
            os: "linux".into(),
        }],
        structure_bindings: vec![llmlang_spg::selected_manifest::StructureBinding {
            structure_name: "example.Address".into(),
            target_abi_profile: target_abi_profile.clone(),
            type_hash: type_hash.clone(),
        }],
        imports,
        exports: vec![llmlang_spg::selected_manifest::Export {
            interface_hash: interface.clone(),
            declaration: llmlang_spg::CExport {
                abi: llmlang_spg::LINUX_X86_64_C_ABI.into(),
                symbol: "llmlang_c_f".into(),
                signature: None,
            },
        }],
        constants: vec![constant_hash.clone()],
        structures: vec![structure],
        static_variables: static_hashes,
        contract_requests: vec![llmlang_spg::selected_manifest::ContractRequest {
            contract_hash: contract,
            user_request_texts: Default::default(),
        }],
        roots: vec![
            llmlang_spg::selected_manifest::SemanticRoot::EntryPoint {
                impl_hash: scalar.impl_hash.clone(),
            },
            llmlang_spg::selected_manifest::SemanticRoot::Constant { constant_hash },
        ],
    };
    let version_hash = selected.version_hash().unwrap();
    package
        .tables
        .get_mut("versions")
        .unwrap()
        .insert(
            version_hash.clone(),
            serde_json::json!({
                "version_hash": version_hash,
                "selected_manifest": selected.projection().unwrap(),
            }),
        );
    package
        .tables
        .get_mut("bindings")
        .unwrap()
        .insert(
            format!("{}:{}::linux", version_hash, interface),
            serde_json::json!({
                "version_hash": version_hash, "interface_hash": interface,
                "impl_hash": scalar.impl_hash, "arch": "", "os": "linux",
            }),
        );
    let structure_bindings_key = target_abi_profile
        .binding_key(&version_hash, "example.Address")
        .unwrap();
    package
        .tables
        .get_mut("structure_bindings")
        .unwrap()
        .insert(
            structure_bindings_key,
            serde_json::json!({
                "version_hash": version_hash, "structure_name": "example.Address",
                "target_abi_profile": target_abi_profile, "type_hash": type_hash,
            }),
        );
    package
        .tables
        .get_mut("exports")
        .unwrap()
        .insert(
            format!("{version_hash}:{interface}"),
            serde_json::json!({
                "version_hash": version_hash, "interface_hash": interface,
                "declaration": {"abi": llmlang_spg::LINUX_X86_64_C_ABI, "symbol": "llmlang_c_f"},
            }),
        );
    package
}

#[test]
fn unified_interface_save_rejects_stale_hash_and_malformed_prototype() {
    let root = tempfile::tempdir().unwrap();
    let package = complete_unified_package();
    for (field, value) in [
        ("name", "example.changed".to_owned()),
        ("public_contract_hash", "cc".repeat(32)),
        ("function_signature_hash", "dd".repeat(32)),
        ("function_signature_hash", "AA".repeat(32)),
    ] {
        let mut broken = package.clone();
        let row = broken.tables.get_mut("interfaces").unwrap().values_mut().next().unwrap();
        row[field] = serde_json::json!(value);
        let path = root.path().join(field);
        assert!(save(&path, &broken, SaveOptions::default()).is_err());
        assert!(!path.exists());
    }
}

#[test]
fn selected_members_survive_cache_reload_and_exclude_provider_only_rows() {
    use llmlang_spg::{load_graph, Graph, GraphLoadOptions, Relation};
    use llmlang_spg::unified_imports::{Import, ImportType};

    let owner = Some("example.pkg");
    let mut package = complete_unified_package();
    // The wire-format fixture uses an opaque obligation kind. Graph
    // admission requires the concrete kind matching its caller-only pins.
    let obligations = package.tables.get_mut("verification_obligations").unwrap();
    obligations.values_mut().next().unwrap()["kind"] = serde_json::json!("body_conformance");
    let version = package.tables["versions"].keys().next().unwrap();
    let selected = &package.tables["versions"][version]["selected_manifest"];
    let implementation = selected["implementations"][0].as_str().unwrap();
    // The structure binding selects this type without a separate type root.
    // Its layout and the scalar's signature are only transitive references.
    let mut expected = Vec::new();
    for table in [
        "imports", "interfaces", "contracts", "bindings", "structure_bindings", "exports",
        "structures", "structure_types", "static_variables", "constants",
    ] {
        expected.extend(package.tables[table].keys().map(|key| (table, key.clone())));
    }
    expected.push(("functions", implementation.to_owned()));
    expected.sort();
    let check = |graph: &Graph| {
        let publication = graph.get("versions", &[version]).unwrap();
        let mut members = Vec::new();
        for (relation, target) in publication.outgoing() {
            assert_eq!(relation, Relation::SelectedMember);
            members.push((target.object().table, target.object().storage_key.clone()));
            let mut owners = target.incoming().filter(|(r, _)| *r == Relation::SelectedMember);
            assert_eq!(owners.next().unwrap().1.object().storage_key, *version);
            assert!(owners.next().is_none());
        }
        members.sort();
        assert_eq!(members, expected);
    };

    let memory = Graph::from_named_package(&package, owner).unwrap();
    check(&memory);
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("published");
    save(&path, &package, SaveOptions::default()).unwrap();
    let reload = |previous| load_graph(&path, &SUPPORTED_LANGUAGE_VERSIONS, GraphLoadOptions {
        package_name: owner, previous, ..Default::default()
    }).unwrap();
    let cold = reload(None);
    check(&cold);
    let cached = reload(Some(&cold));
    check(&cached);
    assert!(std::sync::Arc::ptr_eq(
        cold.get("versions", &[version]).unwrap().object(),
        cached.get("versions", &[version]).unwrap().object(),
    ));

    let mut linked = package.clone();
    let extra = Import {
        library: "provider_only".into(), kind: ImportType::StaticLibraryOnly, version: None,
    };
    linked.tables.get_mut("imports").unwrap()
        .insert(extra.key(), serde_json::to_value(&extra).unwrap());
    assert!(Graph::from_named_package(&linked, owner).is_err());
    let graph = Graph::from_linked_package(&linked, owner).unwrap();
    check(&graph);
    assert!(!graph.get("imports", &[&extra.key()]).unwrap().incoming()
        .any(|(relation, _)| relation == Relation::SelectedMember));
}

#[test]
fn complete_unified_package_round_trips_through_every_table() {
    use llmlang_spg::load_record;

    let root = tempfile::tempdir().unwrap();
    let package = complete_unified_package();
    assert_eq!(package.tables.len(), 17);
    let path = root.path().join("unified");
    save(&path, &package, SaveOptions { write_text_dump: true }).unwrap();

    // The stored manifest carries exactly the three unified members.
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
    for table in llmlang_spg::TABLES {
        assert_eq!(
            loaded.tables[table], package.tables[table],
            "{table} rows must survive the round trip unchanged"
        );
    }

    // Every row of every table resolves through the single-record read
    // path, unified tables and historical tables alike.
    for (table, rows) in &loaded.tables {
        for (key, row) in rows {
            let hash = llmlang_spg::content_hash(key, row).unwrap();
            assert_eq!(
                load_record(&path, versions, table, &hash, None).unwrap().unwrap(),
                (key.clone(), row.clone()),
                "{table}:{key}",
            );
        }
    }

    // The stamps bind the selected version: the binding, the structure
    // binding and the export rows carry the VersionHash of the VERSIONS row.
    let version_hash = loaded.tables["versions"].keys().next().unwrap().clone();
    for table in ["bindings", "structure_bindings", "exports"] {
        for row in loaded.tables[table].values() {
            assert_eq!(row["version_hash"], version_hash, "{table}");
        }
    }
}

#[test]
fn unified_dumps_are_deterministic_and_rejections_leave_no_directory() {
    let root = tempfile::tempdir().unwrap();
    let package = complete_unified_package();

    // Repeated saves produce byte-identical directories (deterministic
    // dumps): manifest, every dump, every index and every text dump.
    let first = root.path().join("first");
    let second = root.path().join("second");
    save(&first, &package, SaveOptions { write_text_dump: true }).unwrap();
    save(&second, &package, SaveOptions { write_text_dump: true }).unwrap();
    let mut names: Vec<_> = fs::read_dir(&first)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    let mut other: Vec<_> = fs::read_dir(&second)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    other.sort();
    assert_eq!(names, other);
    for name in &names {
        assert_eq!(
            fs::read(first.join(name)).unwrap(),
            fs::read(second.join(name)).unwrap(),
            "{}",
            name.to_string_lossy()
        );
    }

    // An interrupted publication leaves no partial directory: a broken row
    // in an early table fails the write inside the staging area, the
    // destination is never created and no staging directory survives.
    // The stamped selection is checked before any frames are written.
    let mut broken = package.clone();
    let binding_key = broken.tables["bindings"].keys().next().unwrap().clone();
    let row = broken
        .tables
        .get_mut("bindings")
        .unwrap()
        .get_mut(&binding_key)
        .unwrap();
    row["os"] = serde_json::json!("made-up");
    let destination = root.path().join("broken");
    let before: Vec<_> = fs::read_dir(root.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    let error = save(&destination, &broken, SaveOptions::default()).unwrap_err();
    assert!(!error.to_string().is_empty());
    assert!(!destination.exists());
    let after: Vec<_> = fs::read_dir(root.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(before, after);

    // The closed table set (T-1): an extra table file fails the load
    // before any record is read, while a non-table file stays ignored.
    let extra = root.path().join("extra");
    fs_extra_copy(&first, &extra);
    fs::write(extra.join("legacy.dump"), DUMP_MAGIC).unwrap();
    let error = load(&extra, &[CALLABLE_EFFECTS_LANGUAGE_VERSION], LoadOptions::default())
        .unwrap_err()
        .to_string();
    assert!(error.contains("unexpected table legacy"), "{error}");
    for name in ["legacy.dump", "legacy.index.json"] {
        fs::write(extra.join(name), DUMP_MAGIC).unwrap();
        let error = llmlang_spg::load_graph(
            &extra, &[CALLABLE_EFFECTS_LANGUAGE_VERSION], Default::default(),
        ).unwrap_err();
        assert!(error.to_string().contains("unexpected table legacy"), "{error}");
        fs::remove_file(extra.join(name)).unwrap();
    }
    fs::write(extra.join("notes.txt"), "ignored").unwrap();
    load(&extra, &[CALLABLE_EFFECTS_LANGUAGE_VERSION], LoadOptions::default()).unwrap();
}

fn fs_extra_copy(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            fs::copy(entry.path(), destination.join(entry.file_name())).unwrap();
        }
    }
}

#[test]
fn historical_packages_resave_byte_identical() {
    // The unified increments leave the historical profiles untouched: every
    // shipped package reloads and re-saves with byte-identical artifacts.
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let root = tempfile::tempdir().unwrap();
    for entry in fs::read_dir(&packages).unwrap() {
        let path = entry.unwrap().path();
        if !path.join("manifest.json").is_file() {
            continue;
        }
        let package = load(&path, SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default())
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert!(!package.is_unified_profile());
        let resave = root.path().join(path.file_name().unwrap());
        save(&resave, &package, SaveOptions { write_text_dump: true }).unwrap();
        for file in fs::read_dir(&resave).unwrap() {
            let name = file.unwrap().file_name();
            let stored = fs::read(resave.join(&name)).unwrap();
            let original = fs::read(path.join(&name))
                .unwrap_or_else(|error| panic!("{}: {}: {error}", path.display(), name.to_string_lossy()));
            assert_eq!(stored, original, "{}: {}", path.display(), name.to_string_lossy());
        }
    }
}

#[test]
fn indexes_are_deterministic_across_saves() {
    use llmlang_spg::content_hash;
    use std::collections::BTreeSet;

    let root = tempfile::tempdir().unwrap();
    let package = complete_unified_package();

    // Two independent saves of one package produce byte-identical index
    // files for every table of the closed 17-table set (T-1). The index is
    // deterministic because the rows are written in the ascending
    // storage-key order of the table map (T-2) and every index key is the
    // record's storage Content Hash (T-5).
    let first = root.path().join("first");
    let second = root.path().join("second");
    save(&first, &package, SaveOptions { write_text_dump: true }).unwrap();
    save(&second, &package, SaveOptions { write_text_dump: true }).unwrap();
    for table in unified_tables() {
        let name = format!("{table}.index.json");
        let first_bytes = fs::read(first.join(&name)).unwrap();
        let second_bytes = fs::read(second.join(&name)).unwrap();
        assert_eq!(
            first_bytes, second_bytes,
            "{table}: index must be byte-identical across independent saves"
        );

        // The index key set equals the storage Content Hash set of the
        // table's rows: an index digest matches exactly the row content it
        // addresses, once each (T-5, V-9, V-10).
        let index: BTreeMap<String, u64> = serde_json::from_slice(&first_bytes).unwrap();
        let keys: BTreeSet<String> = index.keys().cloned().collect();
        let expected: BTreeSet<String> = package.tables[table]
            .iter()
            .map(|(key, row)| content_hash(key, row).unwrap())
            .collect();
        assert_eq!(keys, expected, "{table}: index keys must equal the row Content Hashes");

        // The Protobuf JSON text dumps (section 5.9) belong to the same
        // deterministic representation.
        let text = format!("{table}.json");
        assert_eq!(
            fs::read(first.join(&text)).unwrap(),
            fs::read(second.join(&text)).unwrap(),
            "{table}: text dump must be byte-identical across independent saves"
        );
    }
}

#[test]
fn cache_hit_path_validates_profile_membership() {
    use llmlang_spg::{content_hash, load_record};

    let root = tempfile::tempdir().unwrap();
    let package = complete_unified_package();
    let path = root.path().join("unified");
    save(&path, &package, SaveOptions::default()).unwrap();
    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];

    let (function_key, function_row) = package.tables["functions"]
        .iter()
        .find(|(_, row)| row["canonical_body"].get("body").is_some())
        .map(|(key, row)| (key.clone(), row.clone()))
        .unwrap();
    let function_hash = content_hash(&function_key, &function_row).unwrap();

    // A mutated dump byte under a preserved index: without the cache the
    // indexed offset no longer yields the record and the read fails.
    let index: BTreeMap<String, u64> =
        serde_json::from_slice(&fs::read(path.join("functions.index.json")).unwrap()).unwrap();
    let offset = index[&function_hash] as usize;
    let mut dump = fs::read(path.join("functions.dump")).unwrap();
    dump[offset + 12] ^= 0xff; // a byte of the frame's stored Content Hash
    fs::write(path.join("functions.dump"), &dump).unwrap();
    assert!(load_record(&path, versions, "functions", &function_hash, None).is_err());

    // A cache hit short-circuits the damaged dump, and the cached row is
    // validated again under the profile selected from the manifest members
    // before it is returned: the genuine entry passes.
    let valid = BTreeMap::from([(
        function_hash.clone(),
        (function_key.clone(), function_row.clone()),
    )]);
    assert_eq!(
        load_record(&path, versions, "functions", &function_hash, Some(&valid))
            .unwrap()
            .unwrap(),
        (function_key.clone(), function_row.clone()),
    );

    // A tampered body under the same cache key fails the identity
    // re-derivation (U-FN-2, U-FN-3): the cache hit cannot bypass the
    // profile-membership validation.
    let mut tampered = function_row.clone();
    tampered["canonical_body"]["body"]["statements"][0]["value"]["value"] = serde_json::json!(43);
    let cache = BTreeMap::from([(function_hash.clone(), (function_key.clone(), tampered))]);
    let error = load_record(&path, versions, "functions", &function_hash, Some(&cache))
        .unwrap_err()
        .to_string();
    assert!(error.contains("identity mismatch"), "{error}");

    // A valid row of another function under this hash fails the storage
    // Content Hash re-check.
    let other = package.tables["functions"]
        .iter()
        .find(|(key, _)| *key != &function_key)
        .map(|(key, row)| (key.clone(), row.clone()))
        .unwrap();
    let cache = BTreeMap::from([(function_hash.clone(), other)]);
    let error = load_record(&path, versions, "functions", &function_hash, Some(&cache))
        .unwrap_err()
        .to_string();
    assert!(error.contains("content hash mismatch"), "{error}");

    // A hash missing from the index is not served from the cache even when
    // a candidate row is supplied: the index lookup precedes any cache use.
    let absent = "11".repeat(32);
    let cache = BTreeMap::from([(absent.clone(), (function_key, function_row))]);
    assert_eq!(
        load_record(&path, versions, "functions", &absent, Some(&cache)).unwrap(),
        None,
    );

    // Every unified table revalidates its cached rows under the profile
    // rules before returning them.
    let imports_key = package.tables["imports"].keys().next().unwrap().clone();
    let imports_row = package.tables["imports"][&imports_key].clone();
    let imports_hash = content_hash(&imports_key, &imports_row).unwrap();
    let mut historical = imports_row.clone();
    historical["provider"] = serde_json::json!({"name": "libexample.so"});
    let cache = BTreeMap::from([(imports_hash, (imports_key, historical))]);
    let error = load_record(
        &path, versions, "imports",
        cache.keys().next().unwrap(), Some(&cache),
    ).unwrap_err().to_string();
    assert!(error.contains("unknown field"), "{error}");

    let version_key = package.tables["versions"].keys().next().unwrap().clone();
    let version_row = package.tables["versions"][&version_key].clone();
    let version_hash = content_hash(&version_key, &version_row).unwrap();
    let mut substituted = version_row.clone();
    substituted["selected_manifest"]["constants"] = serde_json::json!(["12".repeat(32)]);
    let cache = BTreeMap::from([(version_hash, (version_key, substituted))]);
    let error = load_record(
        &path, versions, "versions",
        cache.keys().next().unwrap(), Some(&cache),
    ).unwrap_err().to_string();
    assert!(error.contains("version hash does not match"), "{error}");

    let static_key = package.tables["static_variables"].keys().next().unwrap().clone();
    let static_row = package.tables["static_variables"][&static_key].clone();
    let static_hash = content_hash(&static_key, &static_row).unwrap();
    let mut renamed = static_row.clone();
    renamed["name"] = serde_json::json!("not an identifier");
    let cache = BTreeMap::from([(static_hash, (static_key, renamed))]);
    let error = load_record(
        &path, versions, "static_variables",
        cache.keys().next().unwrap(), Some(&cache),
    ).unwrap_err().to_string();
    assert!(error.contains("ASCII identifier"), "{error}");
}

#[test]
fn rebuild_index_reproduces_the_index() {
    use llmlang_spg::rebuild_index;

    let root = tempfile::tempdir().unwrap();
    let package = complete_unified_package();
    let path = root.path().join("unified");
    save(&path, &package, SaveOptions::default()).unwrap();
    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];

    // Rebuilding every table index from the verified dump reproduces the
    // written index byte-identically, including the empty tables.
    let mut originals = BTreeMap::new();
    for table in unified_tables() {
        let file = path.join(format!("{table}.index.json"));
        let original = fs::read(&file).unwrap();
        let rebuilt = rebuild_index(&path, versions, table).unwrap();
        assert_eq!(
            fs::read(&file).unwrap(),
            original,
            "{table}: rebuilt index must be byte-identical"
        );
        let parsed: BTreeMap<String, u64> = serde_json::from_slice(&original).unwrap();
        assert_eq!(rebuilt, parsed, "{table}: rebuilt index must equal the stored index");
        originals.insert(table, original);
    }

    // A damaged index fails the load and is restored byte-identically by
    // the rebuild; the whole package loads again afterwards.
    let file = path.join("functions.index.json");
    let original = originals["functions"].clone();
    fs::write(&file, "{}\n").unwrap();
    let error = load(&path, versions, LoadOptions::default()).unwrap_err().to_string();
    assert!(error.contains("index does not describe dump"), "{error}");
    rebuild_index(&path, versions, "functions").unwrap();
    assert_eq!(fs::read(&file).unwrap(), original);
    load(&path, versions, LoadOptions::default()).unwrap();

    // A rebuild refuses a dump that fails validation instead of writing an
    // index over it.
    let mut damaged = fs::read(path.join("functions.dump")).unwrap();
    damaged[0] = b'X';
    fs::write(path.join("functions.dump"), &damaged).unwrap();
    assert!(rebuild_index(&path, versions, "functions").is_err());
}

/// The vector fixture of the unified Snapshot ID (plan item 063): a minimal
/// in-memory package whose complete preimage is reproducible by hand. The
/// rows are illustrative formula material, not an admitted publication;
/// table admission belongs to the save, load and graph paths.
fn snapshot_vector_package() -> Package {
    let mut package = Package::empty(Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .unwrap();
    let contract = "11".repeat(32);
    package.tables.get_mut("contracts").unwrap().insert(contract.clone(), serde_json::json!({
        "contract_hash": contract, "contract_kind": "function",
        "review_records": [], "user_request_texts": ["clean arithmetic"],
    }));
    package.tables.get_mut("imports").unwrap().insert(
        "dep.pkg:native_package".to_owned(),
        serde_json::json!({"library": "dep.pkg", "type": "native_package", "version": "22".repeat(32)}),
    );
    package.tables.get_mut("verification_runs").unwrap().insert(
        "run-1".to_owned(),
        serde_json::json!({
            "run_id": "run-1", "obligation_hash": "33".repeat(32), "status": "VERIFIED",
            "toolchain_digest": "44".repeat(32), "checked_at": "2026-12-14T00:00:00Z",
        }),
    );
    package
}

/// The pinned vector of the unified Snapshot ID (plan item 063, proposed
/// framing), cross-checked with an independent Python canonical-JSON SHA-256
/// script over the same fixture:
///
/// ```python
/// import hashlib, json
/// def canon(v):
///     if isinstance(v, dict):
///         return "{" + ",".join(json.dumps(k) + ":" + canon(x)
///                               for k, x in sorted(v.items())) + "}"
///     if isinstance(v, list):
///         return "[" + ",".join(canon(x) for x in v) + "]"
///     return json.dumps(v, separators=(",", ":"))
/// def ch(key, row):
///     return hashlib.sha256(b"llmlang-spg-content/v1\x00"
///         + canon({"key": key, "content": row}).encode()).hexdigest()
/// def t(rows):
///     return [{"content_hash": ch(k, r), "key": k} for k, r in sorted(rows.items())]
/// contracts = {"11" * 32: {"contract_hash": "11" * 32,
///     "contract_kind": "function", "review_records": [],
///     "user_request_texts": ["clean arithmetic"]}}
/// imports = {"dep.pkg:native_package": {"library": "dep.pkg",
///     "type": "native_package", "version": "22" * 32}}
/// runs = {"run-1": {"run_id": "run-1", "obligation_hash": "33" * 32,
///     "status": "VERIFIED", "toolchain_digest": "44" * 32,
///     "checked_at": "2026-12-14T00:00:00Z"}}
/// empty = []
/// tables = {"bindings": empty, "constants": empty, "contract_rules": empty,
///     "contracts": t(contracts), "exports": empty,
///     "function_signatures": empty, "functions": empty, "imports": t(imports),
///     "interfaces": empty, "static_variables": empty,
///     "structure_bindings": empty, "structure_layouts": empty,
///     "structure_types": empty, "structures": empty,
///     "verification_obligations": empty, "verification_runs": t(runs),
///     "versions": empty}
/// pre = canon({"package": "vector.pkg", "profile": "2.5.8.1.1",
///     "language_version": "2.5.8.1.1",
///     "language_component_registry_digest":
///         "455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6",
///     "tables": tables})
/// assert hashlib.sha256(b"llmlang-spg-snapshot/v1\x00" + pre.encode()).hexdigest()
///     == "6e149f116d9cf35083ff7fb2615a004ef66620d5b496cad8c83307ec2c67cdee"
/// ```
#[test]
fn unified_snapshot_id_matches_the_independent_vector() {
    use llmlang_spg::selected_manifest::SelectedManifest;
    use llmlang_spg::unified_imports::{Import, ImportType};

    let package = snapshot_vector_package();
    let id = llmlang_spg::unified_snapshot_id("vector.pkg", &package.manifest, &package.tables)
        .unwrap();
    assert_eq!(id, "6e149f116d9cf35083ff7fb2615a004ef66620d5b496cad8c83307ec2c67cdee");

    // The pinned selection hash is a projection identity over the selection
    // plus the import pins (P021); it does not substitute for the Snapshot
    // ID even over the same pin data.
    let pinned = SelectedManifest {
        profile: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        implementations: vec![], interfaces: vec![], bindings: vec![],
        structure_bindings: vec![],
        imports: vec![Import {
            library: "dep.pkg".into(),
            kind: ImportType::NativePackage,
            version: Some("22".repeat(32)),
        }],
        exports: vec![], constants: vec![], structures: vec![],
        static_variables: vec![], contract_requests: vec![], roots: vec![],
    }
    .pinned_selection_hash()
    .unwrap();
    assert_ne!(pinned, id, "{pinned}");
}

/// The unified Snapshot ID is the content identity of the complete
/// immutable snapshot (plan item 063): it re-derives from the saved
/// package directory and the owning name alone, and every included table
/// moves it while the VersionHash stays behind its own projection.
#[test]
fn unified_snapshot_identity_covers_the_immutable_snapshot() {
    let root = tempfile::tempdir().unwrap();
    let package = complete_unified_package();
    let id = |package: &Package| {
        llmlang_spg::unified_snapshot_id("example.pkg", &package.manifest, &package.tables)
            .unwrap()
    };
    let initial = id(&package);

    // The identity re-derives from the saved directory: save and load the
    // fixture and recompute over the loaded rows.
    let path = root.path().join("unified");
    save(&path, &package, SaveOptions::default()).unwrap();
    let loaded = load(&path, &[CALLABLE_EFFECTS_LANGUAGE_VERSION], LoadOptions::default()).unwrap();
    assert_eq!(id(&loaded), initial);

    // The selected import version is Snapshot ID data (U-IMP-6): re-pinning
    // the native-package slot changes the identity while the VersionHash,
    // keyed by the untouched self-verifying VERSIONS row, stays the same
    // (the criterion of plan item 063).
    let version_hash = package.tables["versions"].keys().next().unwrap().clone();
    let mut repinned = package.clone();
    repinned.tables.get_mut("imports").unwrap()
        .get_mut("exact.native_package:native_package").unwrap()["version"] =
        serde_json::json!("55".repeat(32));
    assert_ne!(id(&repinned), initial);
    assert_eq!(repinned.tables["versions"].keys().next().unwrap(), &version_hash);

    // Included verification history is Snapshot ID data (022): an equal
    // version with different evidence remains a separate snapshot.
    let mut rerun = package.clone();
    rerun.tables.get_mut("verification_runs").unwrap()
        .get_mut("run-1").unwrap()["status"] = serde_json::json!("REJECTED");
    assert_ne!(id(&rerun), initial);

    // Every version-stamped row is Snapshot ID data: moving a stamped
    // binding changes the identity without touching the VERSIONS row.
    let mut moved = package.clone();
    let binding_key = moved.tables["bindings"].keys().next().unwrap().clone();
    moved.tables.get_mut("bindings").unwrap()
        .get_mut(&binding_key).unwrap()["os"] = serde_json::json!("macos");
    assert_ne!(id(&moved), initial);

    // An empty table is part of the closed set: inserting the first row of
    // a previously empty table changes the identity too.
    let mut seeded = package.clone();
    let obligation = "ee".repeat(32);
    seeded.tables.get_mut("verification_obligations").unwrap().insert(
        obligation.clone(),
        serde_json::json!({
            "obligation_hash": obligation, "kind": "contract",
            "caller_impl_hash": "aa".repeat(32),
            "verification_context_hash": "ff".repeat(32),
        }),
    );
    assert_ne!(id(&seeded), initial);
}

// ---------------------------------------------------------------------------
// Fixed identity vectors (plan item 069). Every pinned hash below is
// cross-checked with an independent Python canonical-JSON SHA-256 script in
// the accompanying comment (the 6e149f11 precedent above). The fixtures are
// illustrative vector material, not admitted publications; table admission
// belongs to the save, load and graph paths.
// ---------------------------------------------------------------------------

/// The typed identity-vector manifest: one member of every keyed selection
/// collection over literal hash patterns, with the export row optional.
fn identity_vector_manifest(
    static_hash: &str,
    export_symbol: &str,
    with_export: bool,
) -> llmlang_spg::selected_manifest::SelectedManifest {
    use llmlang_spg::selected_manifest::{
        ContractRequest, Export, FunctionBinding, SemanticRoot, SelectedManifest, StructureBinding,
    };
    use llmlang_spg::structure_layout::TargetAbiProfile;
    use llmlang_spg::unified_imports::{Import, ImportType};
    use std::collections::BTreeSet;

    let mut manifest = SelectedManifest {
        profile: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        implementations: vec!["ab".repeat(32)],
        interfaces: vec!["cd".repeat(32)],
        bindings: vec![FunctionBinding {
            interface_hash: "cd".repeat(32),
            arch: String::new(),
            os: "linux".into(),
            impl_hash: "ab".repeat(32),
        }],
        structure_bindings: vec![StructureBinding {
            structure_name: "Pair".into(),
            target_abi_profile: TargetAbiProfile {
                abi: llmlang_spg::LINUX_X86_64_C_ABI.into(),
                version: 1,
            },
            type_hash: "ef".repeat(32),
        }],
        imports: vec![Import {
            library: "dep.pkg".into(),
            kind: ImportType::NativePackage,
            version: Some("22".repeat(32)),
        }],
        exports: vec![],
        constants: vec!["11".repeat(32)],
        structures: vec!["ee".repeat(32)],
        static_variables: vec![static_hash.to_owned()],
        contract_requests: vec![ContractRequest {
            contract_hash: "aa".repeat(32),
            user_request_texts: BTreeSet::from(["clean arithmetic".to_owned()]),
        }],
        roots: vec![SemanticRoot::EntryPoint { impl_hash: "ab".repeat(32) }],
    };
    if with_export {
        manifest.exports.push(Export {
            interface_hash: "cd".repeat(32),
            declaration: llmlang_spg::CExport {
                abi: llmlang_spg::LINUX_X86_64_C_ABI.into(),
                symbol: export_symbol.into(),
                signature: None,
            },
        });
    }
    manifest
}

/// An empty unified vector package over the owning name `vector.pkg`; each
/// vector test populates the tables it needs.
fn vector_package() -> Package {
    Package::empty(Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .unwrap()
}

/// The Snapshot ID of a vector package under the vector owning name.
fn vector_snapshot_id(package: &Package) -> String {
    llmlang_spg::unified_snapshot_id("vector.pkg", &package.manifest, &package.tables).unwrap()
}

/// Fixed VersionHash vectors for exports and record permutations (plan item
/// 069), cross-checked with an independent Python canonical-JSON SHA-256
/// script over the same typed manifest:
///
/// ```python
/// import hashlib, json
/// def canon(v):
///     if isinstance(v, dict):
///         return "{" + ",".join(json.dumps(k) + ":" + canon(x)
///                               for k, x in sorted(v.items())) + "}"
///     if isinstance(v, list):
///         return "[" + ",".join(canon(x) for x in v) + "]"
///     return json.dumps(v, separators=(",", ":"))
/// def vh(manifest):
///     # The U-VER-2 projection: import versions dropped, member sets sorted.
///     body = dict(manifest,
///         imports=[{"library": row["library"], "type": row["type"]}
///                  for row in manifest["imports"]],
///         implementations=sorted(manifest["implementations"]),
///         constants=sorted(manifest["constants"]))
///     return hashlib.sha256(b"llmlang-selected-publication/v1\x00"
///         + canon(body).encode()).hexdigest()
/// manifest = {"profile": "2.5.8.1.1", "implementations": ["ab" * 32],
///     "interfaces": ["cd" * 32],
///     "bindings": [{"arch": "", "impl_hash": "ab" * 32,
///                   "interface_hash": "cd" * 32, "os": "linux"}],
///     "structure_bindings": [{"structure_name": "Pair",
///         "target_abi_profile": {"abi": "linux-x86_64-sysv", "version": 1},
///         "type_hash": "ef" * 32}],
///     "imports": [{"library": "dep.pkg", "type": "native_package"}],
///     "exports": [], "constants": ["11" * 32], "structures": ["ee" * 32],
///     "static_variables":
///         ["7da1013f348d5fd85f297d4dfac9207c18135b8ef18667bf0c6b0a1cb3707b10"],
///     "contract_requests": [{"contract_hash": "aa" * 32,
///                            "user_request_texts": ["clean arithmetic"]}],
///     "roots": [{"impl_hash": "ab" * 32, "kind": "entry_point"}]}
/// exported = dict(manifest, exports=[{"interface_hash": "cd" * 32,
///     "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_f"}}])
/// assert vh(exported)
///     == "9274f7e0830f749abe11dfcfe94d569180985677fd24e2762106a502f3d7b470"
/// assert vh(manifest)
///     == "51933bdc301eefd6e69414b3c79b4b98f6bac4281b01d6895b9d7fa907dcdf2f"
/// assert vh(dict(exported, exports=[{"interface_hash": "cd" * 32,
///     "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_g"}}]))
///     == "99e1d3a2e9f0079398b1779414489f544f653dda1b5a596e621011abdbd05e7c"
/// permuted = dict(exported, implementations=["12" * 32, "ab" * 32],
///     constants=["22" * 32, "11" * 32])
/// assert vh(permuted)
///     == "c387ae8e48fdb0f1c6ac190cfbf756f1fe7410389da0f0282d7bc9489984cf80"
/// ```
#[test]
fn unified_version_hash_vectors_cover_exports_and_permutations() {
    let static_hash = llmlang_spg::semantic_identity::static_variable_hash(
        "vector.pkg",
        CALLABLE_EFFECTS_LANGUAGE_VERSION,
        &language_component_registry_digest(),
        "counter",
        &"ee".repeat(32),
        "Pair { first: 0, second: 0 }",
    )
    .unwrap();
    assert_eq!(
        static_hash,
        "7da1013f348d5fd85f297d4dfac9207c18135b8ef18667bf0c6b0a1cb3707b10"
    );

    // The export row is VersionHash data: the complete selection with the
    // export, without it and with a different exported symbol each carry a
    // pinned, distinct identity. The contract request text set of the same
    // complete selection is part of the pinned preimage too.
    let exported = identity_vector_manifest(&static_hash, "llmlang_c_f", true);
    assert_eq!(
        exported.version_hash().unwrap(),
        "9274f7e0830f749abe11dfcfe94d569180985677fd24e2762106a502f3d7b470"
    );
    let unexported = identity_vector_manifest(&static_hash, "llmlang_c_f", false);
    assert_eq!(
        unexported.version_hash().unwrap(),
        "51933bdc301eefd6e69414b3c79b4b98f6bac4281b01d6895b9d7fa907dcdf2f"
    );
    let renamed = identity_vector_manifest(&static_hash, "llmlang_c_g", true);
    assert_eq!(
        renamed.version_hash().unwrap(),
        "99e1d3a2e9f0079398b1779414489f544f653dda1b5a596e621011abdbd05e7c"
    );

    // Record permutations are not identity data: the same member sets
    // inserted in ascending and in reversed order hash identically to one
    // pinned vector.
    let mut ascending = identity_vector_manifest(&static_hash, "llmlang_c_f", true);
    ascending.implementations.push("12".repeat(32));
    ascending.constants.push("22".repeat(32));
    let mut reversed = identity_vector_manifest(&static_hash, "llmlang_c_f", true);
    reversed.implementations = vec!["12".repeat(32), "ab".repeat(32)];
    reversed.constants = vec!["22".repeat(32), "11".repeat(32)];
    let permuted = "c387ae8e48fdb0f1c6ac190cfbf756f1fe7410389da0f0282d7bc9489984cf80";
    assert_eq!(ascending.version_hash().unwrap(), permuted);
    assert_eq!(reversed.version_hash().unwrap(), permuted);
}

/// Fixed VersionHash vectors for static initializers (plan item 069). The
/// static variable hash (U-SV-2) commits to the exact `canonical_initializer`
/// text, and the selected manifest carries it into the VersionHash:
///
/// ```python
/// import hashlib, json
/// def canon(v):
///     if isinstance(v, dict):
///         return "{" + ",".join(json.dumps(k) + ":" + canon(x)
///                               for k, x in sorted(v.items())) + "}"
///     if isinstance(v, list):
///         return "[" + ",".join(canon(x) for x in v) + "]"
///     return json.dumps(v, separators=(",", ":"))
/// def ident(domain, value):
///     return hashlib.sha256(domain.encode() + b"\x00"
///         + canon(value).encode()).hexdigest()
/// REG = "455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6"
/// def static_hash(initializer):
///     return ident("llmlang-static-variable-v1", {
///         "name": "counter", "struct_impl_hash": "ee" * 32,
///         "canonical_initializer": initializer, "package": "vector.pkg",
///         "language_version": "2.5.8.1.1",
///         "language_component_registry_digest": REG})
/// a = static_hash("Pair { first: 0, second: 0 }")
/// b = static_hash("Pair { first: 0, second: 7 }")
/// assert a == "7da1013f348d5fd85f297d4dfac9207c18135b8ef18667bf0c6b0a1cb3707b10"
/// assert b == "10e13e47f38ac2191dbaddafcfcf4207d220031fb08624ec1be77fb02f4ea84f"
/// def vh(static):
///     return ident("llmlang-selected-publication/v1", {
///         "profile": "2.5.8.1.1", "implementations": ["ab" * 32],
///         "interfaces": ["cd" * 32],
///         "bindings": [{"arch": "", "impl_hash": "ab" * 32,
///                       "interface_hash": "cd" * 32, "os": "linux"}],
///         "structure_bindings": [{"structure_name": "Pair",
///             "target_abi_profile": {"abi": "linux-x86_64-sysv", "version": 1},
///             "type_hash": "ef" * 32}],
///         "imports": [{"library": "dep.pkg", "type": "native_package"}],
///         "exports": [{"interface_hash": "cd" * 32,
///                      "declaration": {"abi": "linux-x86_64-sysv",
///                                      "symbol": "llmlang_c_f"}}],
///         "constants": ["11" * 32], "structures": ["ee" * 32],
///         "static_variables": [static],
///         "contract_requests": [{"contract_hash": "aa" * 32,
///                                "user_request_texts": ["clean arithmetic"]}],
///         "roots": [{"impl_hash": "ab" * 32, "kind": "entry_point"}]})
/// assert vh(a)
///     == "9274f7e0830f749abe11dfcfe94d569180985677fd24e2762106a502f3d7b470"
/// assert vh(b)
///     == "de4ff77dfc606915f6ea4d0e7519a45e548da79729a1d0e4e5a2ca8eaed215a7"
/// ```
#[test]
fn unified_version_hash_vectors_cover_static_initializers() {
    let static_hash = |initializer: &str| {
        llmlang_spg::semantic_identity::static_variable_hash(
            "vector.pkg",
            CALLABLE_EFFECTS_LANGUAGE_VERSION,
            &language_component_registry_digest(),
            "counter",
            &"ee".repeat(32),
            initializer,
        )
        .unwrap()
    };
    let a = static_hash("Pair { first: 0, second: 0 }");
    let b = static_hash("Pair { first: 0, second: 7 }");
    assert_eq!(
        a,
        "7da1013f348d5fd85f297d4dfac9207c18135b8ef18667bf0c6b0a1cb3707b10"
    );
    assert_eq!(
        b,
        "10e13e47f38ac2191dbaddafcfcf4207d220031fb08624ec1be77fb02f4ea84f"
    );
    assert_ne!(a, b, "the initializer text is static variable identity");

    // The initializer text moves the VersionHash through the selected
    // static_variables list: both selections carry pinned, distinct hashes.
    let first = identity_vector_manifest(&a, "llmlang_c_f", true);
    assert_eq!(
        first.version_hash().unwrap(),
        "9274f7e0830f749abe11dfcfe94d569180985677fd24e2762106a502f3d7b470"
    );
    let second = identity_vector_manifest(&b, "llmlang_c_f", true);
    assert_eq!(
        second.version_hash().unwrap(),
        "de4ff77dfc606915f6ea4d0e7519a45e548da79729a1d0e4e5a2ca8eaed215a7"
    );
    assert_ne!(first.version_hash().unwrap(), second.version_hash().unwrap());
}

/// One import pin state of the matrix: the two-slot selection and its
/// package, with the IMPORTS rows built by the production writer.
fn import_pin_state(sys_version: Option<&str>, native: &str) -> (String, String) {
    use llmlang_spg::selected_manifest::{SemanticRoot, SelectedManifest};
    use llmlang_spg::unified_imports::{Import, ImportType};

    let selected = SelectedManifest {
        profile: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        implementations: vec!["ab".repeat(32)],
        interfaces: vec![],
        bindings: vec![],
        structure_bindings: vec![],
        imports: vec![
            Import {
                library: "dep.pkg".into(),
                kind: ImportType::NativePackage,
                version: Some(native.to_owned()),
            },
            Import {
                library: "sys.lib".into(),
                kind: ImportType::SharedLibraryOnly,
                version: sys_version.map(str::to_owned),
            },
        ],
        exports: vec![],
        constants: vec![],
        structures: vec![],
        static_variables: vec![],
        contract_requests: vec![],
        roots: vec![SemanticRoot::EntryPoint { impl_hash: "ab".repeat(32) }],
    };
    let mut package = vector_package();
    package.tables.insert(
        "imports".into(),
        llmlang_spg::unified_imports::to_rows(&selected.imports, true).unwrap(),
    );
    (
        selected.version_hash().unwrap(),
        vector_snapshot_id(&package),
    )
}

/// The IMPORTS.version matrix (plan item 069): adding, changing and removing
/// a version pin never moves the VersionHash (U-IMP-6, the projection carries
/// the slot keys without versions) while every pin state is its own snapshot
/// with a pinned Snapshot ID, and removing the pin re-derives the exact
/// unpinned identity. Cross-checked with an independent Python script:
///
/// ```python
/// import hashlib, json
/// def canon(v):
///     if isinstance(v, dict):
///         return "{" + ",".join(json.dumps(k) + ":" + canon(x)
///                               for k, x in sorted(v.items())) + "}"
///     if isinstance(v, list):
///         return "[" + ",".join(canon(x) for x in v) + "]"
///     return json.dumps(v, separators=(",", ":"))
/// def ident(domain, value):
///     return hashlib.sha256(domain.encode() + b"\x00"
///         + canon(value).encode()).hexdigest()
/// def ch(key, row):
///     return ident("llmlang-spg-content/v1", {"key": key, "content": row})
/// REG = "455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6"
/// TABLES = ["bindings", "constants", "contract_rules", "contracts", "exports",
///     "function_signatures", "functions", "imports", "interfaces",
///     "static_variables", "structure_bindings", "structure_layouts",
///     "structure_types", "structures", "verification_obligations",
///     "verification_runs", "versions"]
/// def snap_id(imports):
///     listed = {table: [] for table in TABLES}
///     listed["imports"] = [{"content_hash": ch(k, r), "key": k}
///                          for k, r in sorted(imports.items())]
///     return ident("llmlang-spg-snapshot/v1", {
///         "package": "vector.pkg", "profile": "2.5.8.1.1",
///         "language_version": "2.5.8.1.1",
///         "language_component_registry_digest": REG, "tables": listed})
/// def slot(library, kind, version=None):
///     row = {"library": library, "type": kind}
///     if version is not None:
///         row["version"] = version
///     return (library + ":" + kind, row)
/// dep = slot("dep.pkg", "native_package", "22" * 32)
/// dep55 = slot("dep.pkg", "native_package", "55" * 32)
/// sys0 = slot("sys.lib", "shared_library_only")
/// sys1 = slot("sys.lib", "shared_library_only", "1.2")
/// sys2 = slot("sys.lib", "shared_library_only", "2.0")
/// # U-IMP-6: the selection projection carries the slot keys without versions.
/// selection = ident("llmlang-selected-publication/v1", {
///     "profile": "2.5.8.1.1", "implementations": ["ab" * 32], "interfaces": [],
///     "bindings": [], "structure_bindings": [],
///     "imports": [{"library": "dep.pkg", "type": "native_package"},
///                 {"library": "sys.lib", "type": "shared_library_only"}],
///     "exports": [], "constants": [], "structures": [], "static_variables": [],
///     "contract_requests": [],
///     "roots": [{"impl_hash": "ab" * 32, "kind": "entry_point"}]})
/// assert selection
///     == "5e7b021dab240c093aa19373a3d4ec995482d435a40883573edd93119e0ed8c3"
/// assert snap_id(dict([dep, sys0]))
///     == "cb36b10db5a78a2d673a04a2722ba943e7891b70d2b79d0e797929f153bf6f0b"
/// assert snap_id(dict([dep, sys1]))
///     == "3449cf8120b70bd87624c52bda8c4d8e8a6a572961459bd191f845b9afbd9f18"
/// assert snap_id(dict([dep, sys2]))
///     == "16bfd538b89c0622716888c1e655df2301f9127d89acbf2c4accbde130a39098"
/// assert snap_id(dict([dep55, sys0]))
///     == "a51b20dbba232b25138c47509feed630c0ad74b47b33d95e4db12d1440cc1bbc"
/// ```
#[test]
fn unified_import_pin_matrix() {
    let constant_version_hash =
        "5e7b021dab240c093aa19373a3d4ec995482d435a40883573edd93119e0ed8c3";

    // Unpinned: the shared-library slot carries no version member.
    let (vh_unpinned, id_unpinned) = import_pin_state(None, &"22".repeat(32));
    assert_eq!(vh_unpinned, constant_version_hash);
    assert_eq!(
        id_unpinned,
        "cb36b10db5a78a2d673a04a2722ba943e7891b70d2b79d0e797929f153bf6f0b"
    );
    // Adding a pin moves only the Snapshot ID.
    let (vh_added, id_added) = import_pin_state(Some("1.2"), &"22".repeat(32));
    assert_eq!(vh_added, constant_version_hash);
    assert_eq!(
        id_added,
        "3449cf8120b70bd87624c52bda8c4d8e8a6a572961459bd191f845b9afbd9f18"
    );
    // Changing the pin moves only the Snapshot ID.
    let (vh_changed, id_changed) = import_pin_state(Some("2.0"), &"22".repeat(32));
    assert_eq!(vh_changed, constant_version_hash);
    assert_eq!(
        id_changed,
        "16bfd538b89c0622716888c1e655df2301f9127d89acbf2c4accbde130a39098"
    );
    // Re-pinning the native package slot moves only the Snapshot ID too (the
    // plan item 063 criterion, pinned over the two-slot matrix).
    let (vh_native, id_native) = import_pin_state(None, &"55".repeat(32));
    assert_eq!(vh_native, constant_version_hash);
    assert_eq!(
        id_native,
        "a51b20dbba232b25138c47509feed630c0ad74b47b33d95e4db12d1440cc1bbc"
    );
    // Removing the pin re-derives the exact unpinned identity.
    let (_, removed) = import_pin_state(None, &"22".repeat(32));
    assert_eq!(removed, id_unpinned);
    assert_ne!(id_unpinned, id_added);
    assert_ne!(id_added, id_changed);
    assert_ne!(id_unpinned, id_native);
}

/// The illustrative verification run row of the history vectors (the logical
/// unified row shape).
fn vector_run_row(id: &str, hour: &str, status: &str) -> (String, serde_json::Value) {
    (
        id.to_owned(),
        serde_json::json!({
            "run_id": id, "obligation_hash": "33".repeat(32),
            "status": status, "toolchain_digest": "44".repeat(32),
            "checked_at": format!("2026-12-14T{hour}:00:00Z"),
        }),
    )
}

/// The history-vector package: one selected contract row plus the given
/// verification runs.
fn history_vector_package(runs: llmlang_spg::Rows) -> Package {
    let mut package = vector_package();
    let contract = "aa".repeat(32);
    package.tables.get_mut("contracts").unwrap().insert(
        contract.clone(),
        serde_json::json!({
            "contract_hash": contract, "contract_kind": "function",
            "review_records": [], "user_request_texts": ["clean arithmetic"],
        }),
    );
    package.tables.insert("verification_runs".into(), runs);
    package
}

/// Fixed Snapshot ID vectors for the verification history (plan item 069):
/// 0, 1 and 2 included runs are three distinct pinned snapshots, and the
/// same run set rebuilt in another insertion order re-derives the same
/// identity. Cross-checked with an independent Python script:
///
/// ```python
/// import hashlib, json
/// def canon(v):
///     if isinstance(v, dict):
///         return "{" + ",".join(json.dumps(k) + ":" + canon(x)
///                               for k, x in sorted(v.items())) + "}"
///     if isinstance(v, list):
///         return "[" + ",".join(canon(x) for x in v) + "]"
///     return json.dumps(v, separators=(",", ":"))
/// def ident(domain, value):
///     return hashlib.sha256(domain.encode() + b"\x00"
///         + canon(value).encode()).hexdigest()
/// def ch(key, row):
///     return ident("llmlang-spg-content/v1", {"key": key, "content": row})
/// REG = "455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6"
/// TABLES = ["bindings", "constants", "contract_rules", "contracts", "exports",
///     "function_signatures", "functions", "imports", "interfaces",
///     "static_variables", "structure_bindings", "structure_layouts",
///     "structure_types", "structures", "verification_obligations",
///     "verification_runs", "versions"]
/// def snap_id(contracts, runs):
///     listed = {table: [] for table in TABLES}
///     listed["contracts"] = [{"content_hash": ch(k, r), "key": k}
///                            for k, r in sorted(contracts.items())]
///     listed["verification_runs"] = [{"content_hash": ch(k, r), "key": k}
///                                    for k, r in sorted(runs.items())]
///     return ident("llmlang-spg-snapshot/v1", {
///         "package": "vector.pkg", "profile": "2.5.8.1.1",
///         "language_version": "2.5.8.1.1",
///         "language_component_registry_digest": REG, "tables": listed})
/// contract = {"aa" * 32: {"contract_hash": "aa" * 32,
///     "contract_kind": "function", "review_records": [],
///     "user_request_texts": ["clean arithmetic"]}}
/// run1 = {"run-1": {"run_id": "run-1", "obligation_hash": "33" * 32,
///     "status": "VERIFIED", "toolchain_digest": "44" * 32,
///     "checked_at": "2026-12-14T00:00:00Z"}}
/// run2 = {"run-2": {"run_id": "run-2", "obligation_hash": "33" * 32,
///     "status": "PASSED", "toolchain_digest": "44" * 32,
///     "checked_at": "2026-12-14T01:00:00Z"}}
/// assert snap_id(contract, {})
///     == "dba6f0b4b7aa71da19b7a2a285c568961f6776f92c4b3f9ab7fb377a46964642"
/// assert snap_id(contract, run1)
///     == "efda9d4f48adf01c0c7b6edbee1f4feefe44c9ea688d39e72849d563fcfe42b5"
/// assert snap_id(contract, dict(run1, **run2))
///     == "043bada4eb18c3d528aa5ac86aa6c3d1d9bea0f6485eb6bb1f2e23a88781c33d"
/// assert snap_id(contract, dict(run2, **run1))
///     == "043bada4eb18c3d528aa5ac86aa6c3d1d9bea0f6485eb6bb1f2e23a88781c33d"
/// ```
#[test]
fn unified_verification_history_vector() {
    let none = history_vector_package(llmlang_spg::Rows::new());
    assert_eq!(
        vector_snapshot_id(&none),
        "dba6f0b4b7aa71da19b7a2a285c568961f6776f92c4b3f9ab7fb377a46964642"
    );

    let mut one = llmlang_spg::Rows::new();
    let (key, row) = vector_run_row("run-1", "00", "VERIFIED");
    one.insert(key, row);
    let one = history_vector_package(one);
    assert_eq!(
        vector_snapshot_id(&one),
        "efda9d4f48adf01c0c7b6edbee1f4feefe44c9ea688d39e72849d563fcfe42b5"
    );

    let mut two = llmlang_spg::Rows::new();
    let (key, row) = vector_run_row("run-1", "00", "VERIFIED");
    two.insert(key, row);
    let (key, row) = vector_run_row("run-2", "01", "PASSED");
    two.insert(key, row);
    let two = history_vector_package(two);
    assert_eq!(
        vector_snapshot_id(&two),
        "043bada4eb18c3d528aa5ac86aa6c3d1d9bea0f6485eb6bb1f2e23a88781c33d"
    );

    // The same run set rebuilt in reverse insertion order is the same
    // snapshot: run identity is the run content set, not its build order.
    let mut reversed = llmlang_spg::Rows::new();
    let (key, row) = vector_run_row("run-2", "01", "PASSED");
    reversed.insert(key, row);
    let (key, row) = vector_run_row("run-1", "00", "VERIFIED");
    reversed.insert(key, row);
    assert_eq!(vector_snapshot_id(&history_vector_package(reversed)), vector_snapshot_id(&two));

    assert_ne!(vector_snapshot_id(&none), vector_snapshot_id(&one));
    assert_ne!(vector_snapshot_id(&one), vector_snapshot_id(&two));
}

/// Fixed Snapshot ID vectors for extraneous historical objects (plan item
/// 069): an admissible but unselected row moves the Snapshot ID while the
/// selection's VersionHash stays, a table outside the closed set never
/// enters the preimage (T-1) and a historical-format row is rejected by the
/// unified reader instead of joining any identity. Cross-checked with an
/// independent Python script:
///
/// ```python
/// import hashlib, json
/// def canon(v):
///     if isinstance(v, dict):
///         return "{" + ",".join(json.dumps(k) + ":" + canon(x)
///                               for k, x in sorted(v.items())) + "}"
///     if isinstance(v, list):
///         return "[" + ",".join(canon(x) for x in v) + "]"
///     return json.dumps(v, separators=(",", ":"))
/// def ident(domain, value):
///     return hashlib.sha256(domain.encode() + b"\x00"
///         + canon(value).encode()).hexdigest()
/// def ch(key, row):
///     return ident("llmlang-spg-content/v1", {"key": key, "content": row})
/// REG = "455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6"
/// TABLES = ["bindings", "constants", "contract_rules", "contracts", "exports",
///     "function_signatures", "functions", "imports", "interfaces",
///     "static_variables", "structure_bindings", "structure_layouts",
///     "structure_types", "structures", "verification_obligations",
///     "verification_runs", "versions"]
/// def snap_id(contracts):
///     listed = {table: [] for table in TABLES}
///     listed["contracts"] = [{"content_hash": ch(k, r), "key": k}
///                            for k, r in sorted(contracts.items())]
///     return ident("llmlang-spg-snapshot/v1", {
///         "package": "vector.pkg", "profile": "2.5.8.1.1",
///         "language_version": "2.5.8.1.1",
///         "language_component_registry_digest": REG, "tables": listed})
/// selected = {"aa" * 32: {"contract_hash": "aa" * 32,
///     "contract_kind": "function", "review_records": [],
///     "user_request_texts": ["clean arithmetic"]}}
/// extraneous = dict(selected, **{"bb" * 32: {"contract_hash": "bb" * 32,
///     "contract_kind": "function", "review_records": [],
///     "user_request_texts": []}})
/// assert snap_id(selected)
///     == "dba6f0b4b7aa71da19b7a2a285c568961f6776f92c4b3f9ab7fb377a46964642"
/// assert snap_id(extraneous)
///     == "968336751d6cdf8a8c0201b7951b297a9f6d190b417d3f9d3939b71d6ccf2bf5"
/// # The selection projection of the same states: table rows are not members.
/// assert ident("llmlang-selected-publication/v1", {
///     "profile": "2.5.8.1.1", "implementations": [], "interfaces": [],
///     "bindings": [], "structure_bindings": [], "imports": [], "exports": [],
///     "constants": [], "structures": [], "static_variables": [],
///     "contract_requests": [{"contract_hash": "aa" * 32,
///                            "user_request_texts": ["clean arithmetic"]}],
///     "roots": []})
///     == "81f24444a7a7d1aeb0d3d6f4988d5d49eebe4adf16970016434465554b860947"
/// ```
#[test]
fn unified_superfluous_rows_vector() {
    use llmlang_spg::selected_manifest::{ContractRequest, SelectedManifest};
    use std::collections::BTreeSet;

    // The selection references exactly one contract; its VersionHash is
    // table-state data of neither kind and never moves.
    let selected = SelectedManifest {
        profile: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        implementations: vec![],
        interfaces: vec![],
        bindings: vec![],
        structure_bindings: vec![],
        imports: vec![],
        exports: vec![],
        constants: vec![],
        structures: vec![],
        static_variables: vec![],
        contract_requests: vec![ContractRequest {
            contract_hash: "aa".repeat(32),
            user_request_texts: BTreeSet::from(["clean arithmetic".to_owned()]),
        }],
        roots: vec![],
    };
    let constant_version_hash =
        "81f24444a7a7d1aeb0d3d6f4988d5d49eebe4adf16970016434465554b860947";
    assert_eq!(selected.version_hash().unwrap(), constant_version_hash);

    let build = |extraneous: bool| {
        let mut package = vector_package();
        let mut rows = llmlang_spg::Rows::new();
        rows.insert(
            "aa".repeat(32),
            serde_json::json!({
                "contract_hash": "aa".repeat(32), "contract_kind": "function",
                "review_records": [],
                "user_request_texts": ["clean arithmetic"],
            }),
        );
        if extraneous {
            rows.insert(
                "bb".repeat(32),
                serde_json::json!({
                    "contract_hash": "bb".repeat(32), "contract_kind": "function",
                    "review_records": [], "user_request_texts": [],
                }),
            );
        }
        package.tables.insert("contracts".into(), rows);
        package
    };
    let only = build(false);
    let with_extra = build(true);
    assert_eq!(vector_snapshot_id(&only), vector_snapshot_id(&build(false)));
    assert_eq!(
        vector_snapshot_id(&only),
        "dba6f0b4b7aa71da19b7a2a285c568961f6776f92c4b3f9ab7fb377a46964642"
    );
    assert_eq!(
        vector_snapshot_id(&with_extra),
        "968336751d6cdf8a8c0201b7951b297a9f6d190b417d3f9d3939b71d6ccf2bf5"
    );
    assert_ne!(vector_snapshot_id(&only), vector_snapshot_id(&with_extra));
    assert_eq!(selected.version_hash().unwrap(), constant_version_hash);

    // The closed table set (T-1): a table outside the 17-table set never
    // enters the preimage (and is rejected on load), so it cannot move the
    // identity even in memory.
    let mut foreign_table = only.clone();
    foreign_table.tables.insert("legacy".into(), llmlang_spg::Rows::new());
    assert_eq!(vector_snapshot_id(&foreign_table), vector_snapshot_id(&only));

    // A historical-format row (the V17 import columns) fails the unified
    // reader: it can never join a unified identity.
    let mut historical = llmlang_spg::Rows::new();
    historical.insert(
        "x.lib:shared_library_only".to_owned(),
        serde_json::json!({"library": "x.lib", "type": "shared_library_only",
            "importHash": "f".repeat(64)}),
    );
    let error = llmlang_spg::unified_imports::from_rows(&historical, true)
        .unwrap_err()
        .to_string();
    assert!(error.contains("unknown field"), "{error}");
}

#[path = "support/unified_vectors.rs"]
mod unified_vectors;
