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
fn write_empty_package(path: &Path, manifest: &[u8]) {
    fs::create_dir_all(path).unwrap();
    fs::write(path.join("manifest.pb"), manifest).unwrap();
    for table in unified_tables() {
        fs::write(path.join(format!("{table}.dump")), DUMP_MAGIC).unwrap();
        fs::write(path.join(format!("{table}.index.pb")), []).unwrap();
    }
}

fn unified_manifest(edition: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    prost::encoding::string::encode(1, &edition.into(), &mut bytes);
    prost::encoding::string::encode(2, &edition.into(), &mut bytes);
    prost::encoding::string::encode(3, &language_component_registry_digest(), &mut bytes);
    bytes
}

// Decode independently from the package reader to compare the writer's
// actual index against the hashes and offsets of its frames.
fn parse_index(bytes: &[u8]) -> llmlang_spg::Index {
    use prost::Message;
    #[derive(Message)]
    struct IndexEntry {
        #[prost(bytes, tag = "1")]
        hash: Vec<u8>,
        #[prost(uint64, tag = "2")]
        offset: u64,
    }
    #[derive(Message)]
    struct Index {
        #[prost(message, repeated, tag = "1")]
        entries: Vec<IndexEntry>,
    }
    let index = Index::decode(bytes).unwrap();
    assert_eq!(index.encode_to_vec(), bytes);
    assert!(index.entries.windows(2).all(|pair| pair[0].hash < pair[1].hash));
    index.entries.into_iter().map(|e| (hex::encode(e.hash), e.offset)).collect()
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
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("manifest.json"), manifest).unwrap();
        let error = load(&path, &versions, LoadOptions::default()).unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
    }
    let path = root.path().join("unsupported-edition");
    write_empty_package(&path, &unified_manifest("3.0.0.0.0"));
    let error = load(&path, &versions, LoadOptions::default()).unwrap_err();
    assert!(error.to_string().contains("unsupported language_version"), "{error}");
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
        assert!(fs::read(path.join(format!("{table}.index.pb"))).unwrap().is_empty());
        assert!(!path.join(format!("{table}.index.json")).exists());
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

fn historical_packages() -> Vec<std::path::PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths = fs::read_dir(root.join("../../packages")).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("manifest.json").is_file())
        .collect::<Vec<_>>();
    paths.push(root.join("../server/tests/fixtures/bootstrap_spg_framing"));
    paths
}

#[test]
fn current_framing_closure_resaves_canonical_binary_tables() {
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let providers = packages.join("profiles/linux-framing");
    let root = tempfile::tempdir().unwrap();
    for path in [
        providers.join("builtin"), providers.join("syscalls"), providers.join("stdlib"),
        packages.join("bootstrap_spg_framing"),
    ] {
        assert!(!path.join("manifest.json").exists());
        let package = load(&path, SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap();
        assert!(package.is_unified_profile());
        let resave = root.path().join(path.file_name().unwrap());
        save(&resave, &package, SaveOptions::default()).unwrap();
        for file in fs::read_dir(&resave).unwrap() {
            let file = file.unwrap();
            let original = path.join(file.file_name());
            assert_eq!(fs::read(file.path()).unwrap(), fs::read(&original).unwrap(), "{}", original.display());
        }
    }
}

#[test]
fn historical_manifests_of_shipped_packages_keep_reading() {
    for path in historical_packages() {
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
    let mut manifest = unified_manifest(CALLABLE_EFFECTS_LANGUAGE_VERSION);
    prost::encoding::string::encode(5, &"imports_hint".into(), &mut manifest);
    write_empty_package(&path, &manifest);
    let error = load(&path, SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap_err();
    assert!(error.to_string().contains("noncanonical unified manifest"), "{error}");
}

#[test]
fn unified_packages_refuse_missing_duplicate_or_mixed_manifest_fields() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("unified");
    let edition = CALLABLE_EFFECTS_LANGUAGE_VERSION;
    let valid = unified_manifest(edition);
    let mut duplicate = valid.clone();
    prost::encoding::string::encode(1, &edition.into(), &mut duplicate);
    let mut wrong = valid.clone();
    wrong[2] ^= 1; // Profile and edition disagree.
    let invalid = || load(&path, SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).is_err();
    for bytes in [duplicate, wrong, valid[edition.len() + 2..].to_vec(), b"{}".to_vec()] {
        write_empty_package(&path, &bytes);
        assert!(invalid());
    }
    write_empty_package(&path, &valid);
    fs::write(path.join("manifest.json"), historical_manifest("llmlang.spg.tables.v15", edition)).unwrap();
    assert!(invalid());
    fs::remove_file(path.join("manifest.pb")).unwrap();
    let obsolete = serde_json::json!({
        "profile": edition,
        "language_version": edition,
        "language_component_registry_digest": language_component_registry_digest(),
    });
    fs::write(path.join("manifest.json"), obsolete.to_string()).unwrap();
    let error = load(&path, SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap_err();
    assert!(error.to_string().contains("requires a Protobuf manifest"), "{error}");
    fs::remove_file(path.join("manifest.json")).unwrap();
    write_empty_package(&path, &valid);
    fs::write(path.join("functions.index.json"), b"{}\n").unwrap();
    assert!(invalid());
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
    assert_eq!(
        fs::read(path.join("manifest.pb")).unwrap(),
        unified_manifest(CALLABLE_EFFECTS_LANGUAGE_VERSION)
    );
    assert!(!path.join("manifest.json").exists());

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
    for (name, dependencies) in [("empty", ""), ("filled", "builtin")] {
        let path = root.path().join(format!("deps-{name}"));
        let mut manifest = unified_manifest(CALLABLE_EFFECTS_LANGUAGE_VERSION);
        // Even a length-delimited empty field after the three required
        // fields must fail instead of introducing a second source of pins.
        prost::encoding::string::encode(4, &dependencies.into(), &mut manifest);
        write_empty_package(&path, &manifest);
        let error = load(&path, SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap_err();
        assert!(error.to_string().contains("noncanonical unified manifest"), "{error}");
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
fn unified_scan_requires_every_live_frame_and_index() {
    let root = tempfile::tempdir().unwrap();
    let (package, _) = function_package();
    let path = root.path().join("unified");
    save(&path, &package, SaveOptions::default()).unwrap();
    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
    let (loaded, scan) = llmlang_spg::UnifiedScan::load(&path, versions).unwrap();
    assert_eq!(loaded, package);
    let scan = scan.unwrap();
    let matches = || scan.matches(&path, versions, &loaded.manifest);
    assert!(matches().unwrap());
    for table in loaded.tables.keys() {
        for suffix in ["dump", "index.pb"] {
            let file = path.join(format!("{table}.{suffix}"));
            let bytes = fs::read(&file).unwrap();
            fs::write(&file, [bytes.as_slice(), &[0]].concat()).unwrap();
            assert!(!matches().unwrap_or(false), "{table}.{suffix}");
            fs::write(&file, bytes).unwrap();
        }
    }

    // Keep every header and index unchanged while altering the compressed body.
    let functions = path.join("functions.dump");
    let original = fs::read(&functions).unwrap();
    let mut changed = original.clone();
    *changed.last_mut().unwrap() ^= 1;
    fs::write(&functions, changed).unwrap();
    assert!(!matches().unwrap());
    fs::write(&functions, original).unwrap();
    assert!(matches().unwrap());
    assert!(matches!(scan.matches(&path, &[], &loaded.manifest), Err(_)));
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

    // Reconstruct the canonical hash preimage from the decoded logical body.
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
    use llmlang_spg::semantic_identity::static_revision_key;
    use llmlang_spg::{content_hash, load_record};

    let root = tempfile::tempdir().unwrap();
    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let mut package = Package::empty(manifest).as_unified_profile().unwrap();
    let (structure, type_hash, _) =
        stage_record(&mut package, "example.Pair", ["first", "second"]);
    let [counter, total, twin] = record_constructors(
        &mut package, &structure, &type_hash,
        ["first: 0u16, second: 0u16", "first: 0u16, second: 7u16", "first: 1u16, second: 1u16"],
    );
    // The owning package name is an explicit admission input (U-SV-5).
    let static_hash = |name: &str, initializer: &str| {
        static_revision_key("example.pkg", name, &structure, initializer).unwrap()
    };
    let mut statics = llmlang_spg::Rows::new();
    for (name, initializer) in [("counter", counter), ("total", total)] {
        let hash = static_hash(name, &initializer);
        statics.insert(
            hash,
            serde_json::json!({
                "name": name,
                "struct_impl_hash": structure,
                "canonical_initializer": initializer,
            }),
        );
    }
    package.tables.insert("static_variables".into(), statics);

    let path = root.path().join("unified");
    save(&path, &package, SaveOptions { write_text_dump: true }).unwrap();

    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
    let loaded = load(&path, versions, LoadOptions::default()).unwrap();
    assert!(loaded.is_unified_profile());
    assert_eq!(loaded, package);

    // Every row resolves through the single-record read path with its
    // physical revision key.
    for (key, row) in &package.tables["static_variables"] {
        let hash = content_hash(key, row).unwrap();
        let (owner, pair) = llmlang_spg::semantic_identity::static_revision(key).unwrap();
        assert_eq!(hash, pair.content_hash);
        let logical = serde_json::to_string(&(owner, pair.name)).unwrap();
        assert_eq!(hash, content_hash(&logical, row).unwrap());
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
    for member in ["package", "name", "structImplHash", "canonicalInitializer"] {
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
        let initializer = twin.as_str();
        let hash = static_hash(&name, initializer);
        (
            hash.clone(),
            serde_json::json!({
                "name": name,
                "struct_impl_hash": structure,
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
    address_package(AddressStartup::ExactCalls)
}

enum AddressStartup {
    Inline,
    ExactCalls,
}

fn stage_record(
    package: &mut Package, name: &str, [first, second]: [&str; 2],
) -> (String, String, llmlang_spg::structure_layout::TargetAbiProfile) {
    use llmlang_spg::structure_layout::{exact_declaration_row, ExactLayout, TargetAbiProfile};
    // The exact structure family carries its own messages under the
    // unified profile (specification section 4.7).
    let structure_declaration: llmlang_spg::structure::Declaration =
        serde_json::from_value(serde_json::json!({
            "name": name, "parents": [], "copy_policy": "copyable",
            "fields": [{"name": first, "type": "U16"}, {"name": second, "type": "U16"}],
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

    (structure, type_hash, target_abi_profile)
}

/// Stage the record values under the same pure nullary signature and contract.
fn record_constructors<const N: usize>(
    package: &mut Package,
    structure: &str,
    type_hash: &str,
    fields: [&str; N],
) -> [String; N] {
    use llmlang_spg::named_function_text::NamedFunctionText;
    use llmlang_spg::semantic_identity::SemanticFunction;
    use serde_json::json;

    let plain = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
    package.tables.get_mut("contracts").unwrap().insert(plain.into(), json!({
        "contract_hash": plain, "contract_kind": "function",
        "user_request_texts": [], "review_records": [],
    }));
    let sig = package.stage_function_signature(&json!({
        "parameters": [], "result": {"struct_impl_hash": structure},
    })).unwrap();
    let signature = llmlang_spg::resolve_function_signature(
        &package.manifest, &sig,
        package.tables["function_signatures"][&sig]["function_signature_content"].as_str().unwrap(),
    ).unwrap();
    fields.map(|members| {
        let (text, ast) = NamedFunctionText::from_record_constructor(
            &format!("{{ return Record_{structure} {{ {members} }}; }}"),
            &signature,
            type_hash.to_owned(),
        ).unwrap();
        let mut init = SemanticFunction::new(&sig, json!(ast), plain, "x86_64", "linux").unwrap();
        init.named_text = Some(text);
        package.tables.get_mut("functions").unwrap().insert(init.impl_hash.clone(), init.to_row().unwrap());
        format!(r#"call("{}", "{plain}")"#, init.impl_hash)
    })
}

fn address_package(startup: AddressStartup) -> Package {
    use llmlang_spg::constant::{self, Declaration};
    use llmlang_spg::semantic_identity::SemanticFunction;
    use llmlang_spg::selected_manifest::SelectedManifest;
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

    let (structure, type_hash, target_abi_profile) =
        stage_record(&mut package, "example.Address", ["family", "port"]);

    // Static variables with candidate U-SV-2 identities over the structure row.
    let static_hash = |name: &str, initializer: &str| {
        llmlang_spg::semantic_identity::static_revision_key("example.pkg",
            name,
            &structure,
            initializer,
        )
        .unwrap()
    };
    let mut statics = llmlang_spg::Rows::new();
    let mut static_hashes = Vec::new();
    let mut implementations = vec![scalar.impl_hash.clone()];
    let mut contracts = vec![contract.clone()];
    let initializers = match startup {
        AddressStartup::Inline => [
            "Address { family: 0, port: 0 }".into(),
            "Address { family: 10, port: 1 }".into(),
        ],
        AddressStartup::ExactCalls => {
            let calls = record_constructors(
                &mut package, &structure, &type_hash,
                ["family: 0u16, port: 0u16", "family: 10u16, port: 1u16"],
            );
            for call in &calls {
                let (implementation, required) = llmlang_spg::structure_layout::static_call(call).unwrap();
                implementations.push(implementation.into());
                if !contracts.iter().any(|pin| pin == required) {
                    contracts.push(required.into());
                }
            }
            calls
        }
    };
    for (name, initializer) in ["address", "backup"].into_iter().zip(initializers) {
        let hash = static_hash(name, &initializer);
        static_hashes.push(llmlang_spg::semantic_identity::static_revision(&hash).unwrap().1);
        statics.insert(
            hash.clone(),
            serde_json::json!({
                "name": name,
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
        implementations,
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
        contract_requests: contracts.into_iter()
            .map(|contract_hash| llmlang_spg::selected_manifest::ContractRequest {
                contract_hash,
                user_request_texts: Default::default(),
            }).collect(),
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
    assert_eq!(selected["implementations"].as_array().unwrap().len(), 3);
    // The structure binding selects this type without a separate type root.
    // Its layout and the scalar's signature are only transitive references.
    let mut expected = Vec::new();
    for table in [
        "imports", "interfaces", "contracts", "bindings", "structure_bindings", "exports",
        "structures", "structure_types", "static_variables", "constants",
    ] {
        expected.extend(package.tables[table].keys().map(|key| (table, key.clone())));
    }
    // Both initializers and the scalar are selected. The foreign declaration is not.
    expected.extend(package.tables["functions"].iter()
        .filter(|(_, row)| row["canonical_body"].get("body").is_some())
        .map(|(pin, _)| ("functions", pin.clone())));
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
fn inline_address_initializers_are_refused_before_publication() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("inline");
    let error = save(&path, &address_package(AddressStartup::Inline), SaveOptions::default()).unwrap_err();
    assert!(error.to_string().contains("static initializer requires an exact nullary call"), "{error}");
    assert!(!path.exists());
}

#[test]
fn complete_unified_package_round_trips_through_every_table() {
    use llmlang_spg::load_record;

    let root = tempfile::tempdir().unwrap();
    let package = address_package(AddressStartup::ExactCalls);
    assert_eq!(package.tables.len(), 17);
    let path = root.path().join("unified");
    save(&path, &package, SaveOptions { write_text_dump: true }).unwrap();

    // The stored manifest carries exactly the three unified members.
    assert_eq!(
        fs::read(path.join("manifest.pb")).unwrap(),
        unified_manifest(CALLABLE_EFFECTS_LANGUAGE_VERSION)
    );
    assert!(!path.join("manifest.json").exists());

    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
    let loaded = load(&path, versions, LoadOptions::default()).unwrap();
    assert!(loaded.is_unified_profile());
    assert_eq!(loaded, package);
    let binary_only = root.path().join("binary");
    save(&binary_only, &package, SaveOptions::default()).unwrap();
    assert_eq!(
        fs::read(binary_only.join("manifest.pb")).unwrap(),
        fs::read(path.join("manifest.pb")).unwrap(),
    );
    let exported = root.path().join("exported");
    assert_eq!(
        load(&binary_only, versions, LoadOptions {
            write_text_dump: true, text_dump_dir: Some(&exported),
        }).unwrap(),
        package,
    );
    for table in unified_tables() {
        for extension in ["dump", "index.pb"] {
            let name = format!("{table}.{extension}");
            assert_eq!(fs::read(binary_only.join(&name)).unwrap(), fs::read(path.join(&name)).unwrap(), "{name}");
        }
        let name = format!("{table}.json");
        assert!(!binary_only.join(&name).exists(), "{name}");
        assert_eq!(fs::read(exported.join(&name)).unwrap(), fs::read(path.join(&name)).unwrap(), "{name}");
    }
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
    for name in ["legacy.dump", "legacy.index.pb", "legacy.index.json"] {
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
    let root = tempfile::tempdir().unwrap();
    for path in historical_packages() {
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
        let name = format!("{table}.index.pb");
        let first_bytes = fs::read(first.join(&name)).unwrap();
        let second_bytes = fs::read(second.join(&name)).unwrap();
        assert_eq!(
            first_bytes, second_bytes,
            "{table}: index must be byte-identical across independent saves"
        );

        // The index key set equals the storage Content Hash set of the
        // table's rows: an index digest matches exactly the row content it
        // addresses, once each (T-5, V-9, V-10).
        let index: BTreeMap<String, u64> = parse_index(&first_bytes);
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
fn malformed_unified_index_fails_before_cache_lookup() {
    use llmlang_spg::load_record;
    use prost::encoding::{bytes, uint64};

    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("bad-index");
    write_empty_package(&path, &unified_manifest(CALLABLE_EFFECTS_LANGUAGE_VERSION));
    let file = path.join("functions.index.pb");
    let entry = |hash: Vec<u8>, offset| {
        let mut body = Vec::new();
        bytes::encode(1, &hash, &mut body);
        uint64::encode(2, &offset, &mut body);
        let mut message = Vec::new();
        bytes::encode(1, &body, &mut message);
        message
    };
    let one = entry(vec![1; 32], 8);
    let two = entry(vec![2; 32], 50);
    for invalid in [
        b"{}\n".to_vec(), // historical JSON
        [one.clone(), one.clone()].concat(),
        [two, one.clone()].concat(),
        [one, vec![0x18, 1]].concat(), // unknown field
        entry(vec![1; 31], 8),
        entry(vec![1; 32], 7),
    ] {
        fs::write(&file, &invalid).unwrap();
        // An absent hash returns Ok(None) only if the whole index is valid.
        let result = load_record(&path, SUPPORTED_LANGUAGE_VERSIONS, "functions", &"ff".repeat(32), None);
        assert!(result.is_err(), "accepted malformed index {}", hex::encode(invalid));
    }
}

#[test]
fn oversized_unified_metadata_fails_before_decoding() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("oversize");
    write_empty_package(&path, &unified_manifest(CALLABLE_EFFECTS_LANGUAGE_VERSION));
    for name in ["bindings.index.pb", "manifest.pb"] {
        let file = fs::File::create(path.join(name)).unwrap();
        file.set_len(llmlang_spg::MAX_METADATA as u64 + 1).unwrap();
        let error = load(&path, SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap_err();
        assert!(error.to_string().contains("metadata exceeds byte limit"), "{error}");
        file.set_len(0).unwrap();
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
        .find(|(_, row)| row["canonical_body"]["body"]["result"] == "i64")
        .map(|(key, row)| (key.clone(), row.clone()))
        .unwrap();
    let function_hash = content_hash(&function_key, &function_row).unwrap();

    // A mutated dump byte under a preserved index: without the cache the
    // indexed offset no longer yields the record and the read fails.
    let index: BTreeMap<String, u64> =
        parse_index(&fs::read(path.join("functions.index.pb")).unwrap());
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
        let file = path.join(format!("{table}.index.pb"));
        let original = fs::read(&file).unwrap();
        let rebuilt = rebuild_index(&path, versions, table).unwrap();
        assert_eq!(
            fs::read(&file).unwrap(),
            original,
            "{table}: rebuilt index must be byte-identical"
        );
        let parsed: BTreeMap<String, u64> = parse_index(&original);
        assert_eq!(rebuilt, parsed, "{table}: rebuilt index must equal the stored index");
        originals.insert(table, original);
    }

    // A damaged index fails the load and is restored byte-identically by
    // the rebuild; the whole package loads again afterwards.
    let file = path.join("functions.index.pb");
    let original = originals["functions"].clone();
    fs::write(&file, []).unwrap();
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

/// Check a re-pinned package and a changed verification run through the dump
/// reader. Their rows must remain distinguishable at an unchanged VersionHash.
#[test]
fn exact_rows_survive_republication_at_the_same_version() {
    use llmlang_spg::{content_hash, load_record};
    let root = tempfile::tempdir().unwrap();
    let package = address_package(AddressStartup::ExactCalls);
    let versions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
    for (table, key, field, replacement) in [
        ("imports", "exact.native_package:native_package", "version", "55".repeat(32)),
        ("verification_runs", "run-1", "status", "REJECTED".into()),
    ] {
        let path = root.path().join(table);
        let previous = content_hash(key, &package.tables[table][key]).unwrap();
        let mut changed = package.clone();
        changed.tables.get_mut(table).unwrap().get_mut(key).unwrap()[field] =
            serde_json::json!(replacement);
        let current = content_hash(key, &changed.tables[table][key]).unwrap();
        assert_ne!(current, previous);
        save(&path, &changed, SaveOptions::default()).unwrap();
        let loaded = load(&path, versions, LoadOptions::default()).unwrap();
        assert_eq!(loaded, changed);
        assert_eq!(loaded.tables["versions"], package.tables["versions"]);
        assert!(load_record(&path, versions, table, &previous, None).unwrap().is_none());
        assert_eq!(
            load_record(&path, versions, table, &current, None).unwrap().unwrap().1,
            changed.tables[table][key]
        );
    }
}

// Fixed identity vectors (plan item 069). The comments give independent
// Python computations for the VersionHash and per-row Content Hashes.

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
        static_variables: vec![llmlang_spg::semantic_identity::static_revision(static_hash).unwrap().1],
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
///         [{"content_hash":"6a80a9f27c602b8d2ba3a91f56c13d44bf7d04a7464054925f22e682d5e68145","name":"counter"}],
///     "contract_requests": [{"contract_hash": "aa" * 32,
///                            "user_request_texts": ["clean arithmetic"]}],
///     "roots": [{"impl_hash": "ab" * 32, "kind": "entry_point"}]}
/// exported = dict(manifest, exports=[{"interface_hash": "cd" * 32,
///     "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_f"}}])
/// assert vh(exported)
///     == "0172ebc53aae460969d79813ff63454b7e6248b098d977c454c75865bed264a8"
/// assert vh(manifest)
///     == "f14aee9e2ae2223796fd4de8a5edf927ad1c586685e8ca25dd030af9431e2ff0"
/// assert vh(dict(exported, exports=[{"interface_hash": "cd" * 32,
///     "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_g"}}]))
///     == "ad26c7cccdd0757983af374060e1c0e32f42da0834e93ae83fb34d7162c6ed55"
/// permuted = dict(exported, implementations=["12" * 32, "ab" * 32],
///     constants=["22" * 32, "11" * 32])
/// assert vh(permuted)
///     == "b3f526b08229657aca2c9b7445b618f553276477a4781c82040a517f2860444b"
/// ```
#[test]
fn unified_version_hash_vectors_cover_exports_and_permutations() {
    let static_hash = llmlang_spg::semantic_identity::static_revision_key("vector.pkg",
        "counter",
        &"ee".repeat(32),
        "Pair { first: 0, second: 0 }",
    )
    .unwrap();
    assert_eq!(
        llmlang_spg::semantic_identity::static_revision(&static_hash).unwrap().1.content_hash,
        "6a80a9f27c602b8d2ba3a91f56c13d44bf7d04a7464054925f22e682d5e68145"
    );

    // The export row is VersionHash data: the complete selection with the
    // export, without it and with a different exported symbol each carry a
    // pinned, distinct identity. The contract request text set of the same
    // complete selection is part of the pinned preimage too.
    let exported = identity_vector_manifest(&static_hash, "llmlang_c_f", true);
    assert_eq!(
        exported.version_hash().unwrap(),
        "0172ebc53aae460969d79813ff63454b7e6248b098d977c454c75865bed264a8"
    );
    let unexported = identity_vector_manifest(&static_hash, "llmlang_c_f", false);
    assert_eq!(
        unexported.version_hash().unwrap(),
        "f14aee9e2ae2223796fd4de8a5edf927ad1c586685e8ca25dd030af9431e2ff0"
    );
    let renamed = identity_vector_manifest(&static_hash, "llmlang_c_g", true);
    assert_eq!(
        renamed.version_hash().unwrap(),
        "ad26c7cccdd0757983af374060e1c0e32f42da0834e93ae83fb34d7162c6ed55"
    );

    // Repeated identical exports collapse, but a later conflicting declaration
    // must still be compared against the first record under that key.
    let mut repeated = exported.clone();
    repeated.exports.extend(exported.exports.iter().cloned());
    repeated.exports.extend(exported.exports.iter().cloned());
    assert_eq!(repeated.projection().unwrap(), exported.projection().unwrap());
    repeated.exports.extend(renamed.exports.iter().cloned());
    let error = repeated.version_hash().unwrap_err();
    assert!(error.to_string().contains("conflicting selected row key"), "{error}");

    // Record permutations are not identity data: the same member sets
    // inserted in ascending and in reversed order hash identically to one
    // pinned vector.
    let mut ascending = identity_vector_manifest(&static_hash, "llmlang_c_f", true);
    ascending.implementations.push("12".repeat(32));
    ascending.constants.push("22".repeat(32));
    let mut reversed = identity_vector_manifest(&static_hash, "llmlang_c_f", true);
    reversed.implementations = vec!["12".repeat(32), "ab".repeat(32)];
    reversed.constants = vec!["22".repeat(32), "11".repeat(32)];
    let permuted = "b3f526b08229657aca2c9b7445b618f553276477a4781c82040a517f2860444b";
    assert_eq!(ascending.version_hash().unwrap(), permuted);
    assert_eq!(reversed.version_hash().unwrap(), permuted);
}

/// Fixed VersionHash vectors for static initializers (plan item 069). The
/// using T-5 over the logical key and declaration.
#[test]
fn unified_version_hash_vectors_cover_static_initializers() {
    let static_hash = |initializer: &str| {
        llmlang_spg::semantic_identity::static_revision_key("vector.pkg",
            "counter",
            &"ee".repeat(32),
            initializer,
        )
        .unwrap()
    };
    let a = static_hash("Pair { first: 0, second: 0 }");
    let b = static_hash("Pair { first: 0, second: 7 }");
    assert_eq!(
        llmlang_spg::semantic_identity::static_revision(&a).unwrap().1.content_hash,
        "6a80a9f27c602b8d2ba3a91f56c13d44bf7d04a7464054925f22e682d5e68145"
    );
    assert_eq!(
        llmlang_spg::semantic_identity::static_revision(&b).unwrap().1.content_hash,
        "bea139562fa040353a3d17c0b959abfa1e6ff1e5109963eeaa1d38e8e6c0c774"
    );
    assert_ne!(a, b, "the initializer text is static variable identity");

    // The initializer text moves the VersionHash through the selected
    // static_variables list: both selections carry pinned, distinct hashes.
    let first = identity_vector_manifest(&a, "llmlang_c_f", true);
    assert_eq!(
        first.version_hash().unwrap(),
        "0172ebc53aae460969d79813ff63454b7e6248b098d977c454c75865bed264a8"
    );
    let second = identity_vector_manifest(&b, "llmlang_c_f", true);
    assert_eq!(
        second.version_hash().unwrap(),
        "ca34ac6ba2d3b12bbeac85cc06303c5734626604c149981ae05e06c47a1e63de"
    );
    assert_ne!(first.version_hash().unwrap(), second.version_hash().unwrap());
}

/// One import pin state of the matrix: the two-slot selection and its
/// exact import rows built by the production writer.
fn import_pin_state(sys_version: Option<&str>, native: &str) -> (String, llmlang_spg::Rows) {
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
    let rows = llmlang_spg::unified_imports::to_rows(&selected.imports, true).unwrap();
    (selected.version_hash().unwrap(), rows)
}

/// IMPORTS.version changes only the affected row's Content Hash. The
/// importing VersionHash covers both slot keys without their selected pins.
///
/// The following independent computation checks the fixed vectors.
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
/// print([ch(*slot) for slot in [dep, dep55, sys0, sys1, sys2]])
/// ```
#[test]
fn unified_import_pin_matrix() {
    let version = "5e7b021dab240c093aa19373a3d4ec995482d435a40883573edd93119e0ed8c3";
    let dep = "53bd5506f0e8661a3837e00eab2bb882c4b2ed92342b378390ab2f092966e72b";
    let dep55 = "0ff1bf326ff04da4c2467610414fadc7ede8f386cb2c3d01db574277a2252d36";
    let sys0 = "63a4c05af8a3c4b7ec1aeca3e9f6861fd4ba43b38ae3608185e76bb7d61fd00e";
    let sys1 = "91bcf125c3df8711c916a2da94dc9ca8223a28daa279fd515669c4ae6bccda05";
    let sys2 = "27cc8535fbef8d82e20447f62a3725c5061ad3c094c39f663d360f16289be5da";
    for (library, native, native_hash, library_hash) in [
        (None, "22", dep, sys0),
        (Some("1.2"), "22", dep, sys1),
        (Some("2.0"), "22", dep, sys2),
        (None, "55", dep55, sys0),
    ] {
        let (selected, rows) = import_pin_state(library, &native.repeat(32));
        assert_eq!(selected, version);
        let hash = |k: &str| llmlang_spg::content_hash(k, &rows[k]).unwrap();
        assert_eq!(hash("dep.pkg:native_package"), native_hash);
        assert_eq!(hash("sys.lib:shared_library_only"), library_hash);
    }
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

/// Verification history has row-local identities. The Python ch helper
/// above applied separately to the two runs yields these fixed digests.
#[test]
fn unified_verification_history_vector() {
    let run1 = vector_run_row("run-1", "00", "VERIFIED");
    let run2 = vector_run_row("run-2", "01", "PASSED");
    let expected = [
        "be69e335350cc24c2314c6988e260cc59f4b78075887e86d21fdcff6fd561601",
        "53105ad7cb89eb0fe11287427a8cd0bb58516cf93c4703a34e37050578a3c542",
    ];
    for runs in [[run1.clone(), run2.clone()], [run2, run1]] {
        let mut package = vector_package();
        let rows = llmlang_spg::Rows::from(runs);
        package.tables.insert("verification_runs".into(), rows);
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history");
        save(&path, &package, SaveOptions::default()).unwrap();
        let loaded = load(&path, &[CALLABLE_EFFECTS_LANGUAGE_VERSION], LoadOptions::default()).unwrap();
        let hashes: Vec<_> = loaded.tables["verification_runs"].iter()
            .map(|(key, row)| llmlang_spg::content_hash(key, row).unwrap())
            .collect();
        assert_eq!(hashes, expected);
    }
}

/// Adding an unselected row leaves VersionHash intact. Use ident from the
/// import pin vector above.
///
/// ```python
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
    let selected_key = "aa".repeat(32);
    let extra_key = "bb".repeat(32);
    let hash = |pkg: &Package, key: &str| {
        llmlang_spg::content_hash(key, &pkg.tables["contracts"][key]).unwrap()
    };
    assert_eq!(hash(&only, &selected_key), hash(&with_extra, &selected_key));
    assert_eq!(hash(&with_extra, &selected_key),
        "ef76065aca02fc71ff6046d3607a855c465083a86ef7be28e2cbfa0e3ff7855e");
    assert_eq!(hash(&with_extra, &extra_key),
        "87ec01d23739083674974543355dfa659540991ee38cc6c472fa524b313d3b60");
    assert_eq!(selected.version_hash().unwrap(), constant_version_hash);

    // An extra table cannot enter a unified publication.
    let mut foreign_table = only.clone();
    foreign_table.tables.insert("legacy".into(), llmlang_spg::Rows::new());
    let root = tempfile::tempdir().unwrap();
    assert!(save(&root.path().join("extra"), &foreign_table, SaveOptions::default()).is_err());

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

#[test]
fn historical_manifest_cannot_discard_another_profiles_tables() {
    use llmlang_spg::{load_graph, GraphLoadOptions};
    let root = tempfile::tempdir().unwrap();
    let versions = SUPPORTED_LANGUAGE_VERSIONS;
    for (wire, edition) in [
        ("v15", CALLABLE_EFFECTS_LANGUAGE_VERSION),
        ("v16", EXACT_LAYOUTS_LANGUAGE_VERSION),
        ("v17", CALLABLE_EFFECTS_LANGUAGE_VERSION),
    ] {
        let mut package = Package::empty(Manifest {
            language_version: edition.into(),
            language_component_registry_digest: language_component_registry_digest(),
            dependencies: Default::default(),
        });
        if wire == "v17" {
            package.tables.insert("imports".into(), Default::default());
        }
        let path = root.path().join(wire);
        save(&path, &package, SaveOptions::default()).unwrap();
        // Text sidecars and unrelated files have no role in selection.
        fs::write(path.join("static_variables.json"), "[]").unwrap();
        fs::write(path.join("notes.txt"), "ignored").unwrap();
        for file in ["imports.dump", "imports.index.json", "static_variables.dump",
                     "static_variables.index.json", "structures.index.pb"] {
            if wire == "v17" && file.starts_with("imports.") {
                continue;
            }
            let foreign = path.join(file);
            fs::write(&foreign, if file.ends_with(".dump") { DUMP_MAGIC } else { b"{}" }).unwrap();
            let output = root.path().join("text");
            let error = load(&path, versions, LoadOptions {
                write_text_dump: true, text_dump_dir: Some(&output),
            }).unwrap_err();
            assert!(error.to_string().contains(file), "{wire}: {error}");
            assert!(!output.exists());
            assert!(load_graph(&path, versions, GraphLoadOptions::default()).is_err());
            fs::remove_file(foreign).unwrap();
        }
        assert_eq!(load(&path, versions, LoadOptions::default()).unwrap(), package);
        package.tables.insert("static_variables".into(), Default::default());
        let invalid = root.path().join(format!("bad-{wire}"));
        assert!(save(&invalid, &package, SaveOptions::default()).is_err());
        assert!(!invalid.exists());
    }
}

#[test]
fn retained_examples_and_bootstrap_controls_keep_their_historical_wire() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut packages = Vec::new();
    for parent in ["draft/examples", "draft/build/server/tests/fixtures"] {
        for entry in fs::read_dir(root.join(parent)).unwrap() {
            let path = entry.unwrap().path();
            if path.join("manifest.json").exists() {
                packages.push(path);
            }
        }
    }
    for relative in [
        "native-call/scalar_call_fixture", "provider-guard/package", "provider-record/package",
        "replay/scalar_bridge_fixture", "v24-front-end-route-gate-spg", "v24-row-policy-spg",
        "v24-spg-export-spg",
    ] {
        packages.push(root.join("tools/bootstrap").join(relative));
    }
    let dir = tempfile::tempdir().unwrap();
    for (i, path) in packages.iter().enumerate() {
        let package = load(path, SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(!package.is_unified_profile());
        let copy = dir.path().join(i.to_string());
        save(&copy, &package, SaveOptions::default()).unwrap();
        for file in fs::read_dir(&copy).unwrap() {
            let entry = file.unwrap();
            let original = path.join(entry.file_name());
            assert!(fs::read(&original).unwrap() == fs::read(entry.path()).unwrap(),
                "historical bytes changed in {}", original.display());
        }
    }
    let invalid = root.join("tools/bootstrap/invalid-profile");
    let error = load(&invalid, SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap_err();
    assert!(error.to_string().contains("unsupported repository profile"), "{error}");
}

#[test]
fn historical_editions_select_only_the_registered_table_sets() {
    let root = tempfile::tempdir().unwrap();
    let supported = SUPPORTED_LANGUAGE_VERSIONS;
    for &edition in supported {
        let mut package = Package::empty(Manifest {
            language_version: edition.into(),
            language_component_registry_digest: language_component_registry_digest(),
            dependencies: Default::default(),
        });
        let base = if edition == EXACT_LAYOUTS_LANGUAGE_VERSION { "v16" } else { "v15" };
        for (imports, expected) in [(false, base), (true, "v17")] {
            let path = root.path().join(format!("{edition}-{expected}"));
            if imports {
                package.tables.insert("imports".into(), Default::default());
            }
            if imports && edition != CALLABLE_EFFECTS_LANGUAGE_VERSION {
                let error = save(&path, &package, SaveOptions::default()).unwrap_err();
                assert!(error.to_string().contains("imports require"), "{edition}: {error}");
                assert!(!path.exists());
                continue;
            }
            save(&path, &package, SaveOptions::default()).unwrap();
            let manifest = path.join("manifest.json");
            let bytes = fs::read(&manifest).unwrap();
            let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(value["profile"], format!("llmlang.spg.tables.{expected}"));
            assert_eq!(load(&path, supported, LoadOptions::default()).unwrap(), package);
            // Explicitly wrong registrations must fail even with empty tables.
            for profile in ["v15", "v16", "v17"] {
                if profile == expected {
                    continue;
                }
                let name = format!("llmlang.spg.tables.{profile}");
                fs::write(&manifest, historical_manifest(&name, edition)).unwrap();
                assert!(load(&path, supported, LoadOptions::default()).is_err(), "{edition} {profile}");
            }
            fs::write(manifest, bytes).unwrap();
        }
    }
}
