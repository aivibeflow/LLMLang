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
