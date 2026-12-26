//! Large-SPG scale fixtures and measurements (plan item 135).
//!
//! One deterministic fixture generator (`large_unified_fixture`) authors a
//! unified-profile package with an N-function chain and a separate static
//! constructor. The selected entry calls the next function directly. The
//! last function returns a literal. The
//! generator is deterministic by construction — bodies, contracts and pins
//! derive from the index and the seed through exact integer formatting, no
//! random source participates — so a given `(n, seed)` pair reproduces the
//! same package bit for bit.
//!
//! The scale run measures five large-SPG surfaces from plan item 135 that
//! live at the library level:
//!
//! 1. BodyIndex build and rebuild (`FunctionIndex::rebuild` over the N + 1
//!    admitted function rows).
//! 2. VersionHash computation (`SelectedManifest::version_hash` over the
//!    projected N + 1 implementations).
//! 3. Dependency closure (graph admission, the worklist membership closure
//!    and its validation).
//! 4. Package save (`llmlang_spg::save`).
//! 5. Package load and comparison of every stored row (`llmlang_spg::load`).
//!
//! The migration surface (the remaining item-135 surface) is measured by the
//! server-side companion suite `draft/build/server/tests/large_spg_migration.rs`
//! because the production migrator lives in the server crate.
//!
//! Assertions never inspect time. Every assert checks correctness at scale
//! (rebuild equality, closure completeness, VersionHash order independence,
//! complete package equality). The timing values are journal-only diagnostics: when
//! `LLMLANG_LARGE_SPG_RESULTS` names a file, one JSON Lines record with the
//! stage timings and the process peak RSS is appended per run; the Python
//! harness `draft/build/server/tests/large_spg_scale.py` collects those
//! records into the machine-readable research data. `cargo test` runs the
//! small `smoke` test by default; the measurement runs are `#[ignore]`d and
//! driven by the harness with `LLMLANG_LARGE_SPG_N` set. The separate
//! storage boundary test can be run with
//! `cargo test --locked --manifest-path draft/build/library/Cargo.toml --test large_spg_scale -- --ignored --exact version_record_boundary --nocapture`.
//! The U135 observer optionally requests monotonic stage markers and the saved
//! package through `LLMLANG_LARGE_SPG_MARKERS` and `LLMLANG_LARGE_SPG_AUDIT_PACKAGE`.

#[path = "support/large_spg_markers.rs"]
mod large_spg_markers;

use large_spg_markers::StageMeasurements;
use llmlang_spg::graph_membership::{
    selected_manifest_from_graph, validate_membership_closure, ExportRoot, FunctionBindingRoot,
    PublicationSelection,
};
use llmlang_spg::semantic_identity::{FunctionIndex, SemanticFunction};
use llmlang_spg::selected_manifest::SelectedManifest;
use llmlang_spg::structure::Declaration;
use llmlang_spg::structure_layout::exact_declaration_row;
use llmlang_spg::unified_imports::{to_rows, Import, ImportType};
use llmlang_spg::{
    load, save, LoadOptions, Manifest, Package, Rows, SaveOptions,
    CALLABLE_EFFECTS_LANGUAGE_VERSION, LINUX_X86_64_C_ABI, SUPPORTED_LANGUAGE_VERSIONS,
};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::time::Instant;

/// The candidate static-variable identity uses the owning package name (U-SV-5).
const PACKAGE_NAME: &str = "scale.pkg";

fn peak_rss_kib() -> u64 {
    // Linux-only diagnostic of the whole test process: the high-water mark
    // from /proc/self/status. Coarse by design — it attributes the process
    // peak to the run, not to a single stage.
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status.lines().find(|line| line.starts_with("VmHWM:")).and_then(|line| {
                line.split_whitespace().nth(1).and_then(|value| value.parse().ok())
            })
        })
        .expect("Linux /proc/self/status carries VmHWM")
}

fn journal(record: &serde_json::Value) {
    let Some(path) = std::env::var_os("LLMLANG_LARGE_SPG_RESULTS") else {
        return;
    };
    let line = format!("{record}\n");
    let mut file = OpenOptions::new().create(true).append(true).open(&path).expect("results file");
    file.write_all(line.as_bytes()).expect("append results record");
}

fn scalar_body(value: i64) -> serde_json::Value {
    json!({"encoding_version":1, "body":{"parameters":[], "result":"i64",
        "statements":[{"kind":"return","value":{"kind":"i64","value":value}}]}})
}

fn call_body(callee_impl: &str, required: &str) -> serde_json::Value {
    json!({"encoding_version":1, "body":{"parameters":[], "result":"i64",
        "statements":[{"kind":"return","value":{"kind":"direct_call",
            "reference":{"impl_hash": callee_impl, "required_contract_hash": required},
            "signature":{"parameters":[], "result":"i64"}, "arguments":[]}}]}})
}

/// One complete unified-profile fixture at parameterized scale.
///
/// `n` is the function count (`n >= 2`), `seed` offsets every generated
/// identity input. Returns the authored package and the entry implementation
/// hash. The package carries the semantic tables only; the caller stamps the
/// version, bindings and exports rows from the projected publication
/// (`stamp_publication`), because the version row carries the exact
/// projection and must be derived from the closure.
struct Fixture {
    package: Package,
    entry: String,
    interface: String,
    static_hash: String,
}

fn large_unified_fixture(n: usize, seed: u64) -> Fixture {
    chain_fixture(n, seed, n)
}

fn pair_initializer(package: &mut Package, structure: &str, declaration: &Declaration) -> String {
    use llmlang_spg::named_function_text::NamedFunctionText;
    use llmlang_spg::structure_layout::{ExactLayout, TargetAbiProfile};

    let layout = ExactLayout::derive_record(
        structure, declaration,
        TargetAbiProfile { abi: LINUX_X86_64_C_ABI.into(), version: 1 },
        serde_json::from_value(json!({})).unwrap(), |_| None,
    ).unwrap();
    let ty = layout.type_hash().unwrap();
    package.tables.get_mut("structure_types").unwrap().insert(ty.clone(),
        json!({"type_hash":ty, "layout_hash":layout.layout_hash()}));
    package.tables.get_mut("structure_layouts").unwrap().insert(layout.layout_hash().into(), json!(layout));

    let sig = package.stage_function_signature(&json!({
        "parameters": [], "result": {"struct_impl_hash": structure}
    })).unwrap();
    let signature = llmlang_spg::resolve_function_signature(
        &package.manifest, &sig,
        package.tables["function_signatures"][&sig]["function_signature_content"].as_str().unwrap(),
    ).unwrap();
    let (text, ast) = NamedFunctionText::from_record_constructor(
        &format!("{{ return Record_{structure} {{ first: 0i64, second: 0i64 }}; }}"), &signature, ty,
    ).unwrap();
    // The pure constructor has the exact empty function contract.
    let plain = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
    package.tables.get_mut("contracts").unwrap().insert(plain.into(), json!({
        "contract_hash": plain, "contract_kind": "function", "user_request_texts": [], "review_records": [],
    }));
    let mut init = SemanticFunction::new(&sig, json!(ast), plain, "x86_64", "linux").unwrap();
    init.named_text = Some(text);
    package.tables.get_mut("functions").unwrap().insert(init.impl_hash.clone(), json!(init));
    format!(r#"call("{}", "{plain}")"#, init.impl_hash)
}

fn chain_fixture(n: usize, seed: u64, contracts: usize) -> Fixture {
    assert!((1..=n).contains(&contracts));
    assert!(n >= 2, "the call-chain fixture needs at least two functions");
    let edition = CALLABLE_EFFECTS_LANGUAGE_VERSION;
    let manifest = Manifest {
        language_version: edition.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: BTreeMap::new(),
    };
    let mut package = Package::empty(manifest).as_unified_profile().unwrap();

    // One shared signature for the whole chain; the bodies and contracts
    // distinguish the functions.
    let signature = package
        .stage_function_signature(&json!({"parameters": [], "result": "I64"}))
        .unwrap();

    // Each call pins the successor's contract. The timing fixture uses
    // one per function and the boundary control shares a single contract.
    let provided = |index: usize| format!("{:064x}", 1_000 + seed + (index % contracts) as u64);
    let interface = llmlang_spg::semantic_identity::interface_hash("scale.API", &provided(0), &signature).unwrap();
    {
        let rows = package.tables.get_mut("contracts").unwrap();
        for index in 0..contracts {
            rows.insert(provided(index), json!({
                "contract_hash": provided(index), "contract_kind": "function",
                "user_request_texts": [], "review_records": [],
            }));
        }
    }
    package.tables.get_mut("interfaces").unwrap().insert(interface.clone(), json!({
        "interface_hash": interface, "name": "scale.API",
        "public_contract_hash": provided(0), "function_signature_hash": signature,
    }));

    let imports = vec![Import {
        library: "provider.pkg".into(),
        kind: ImportType::NativePackage,
        version: Some(format!("{:064x}", 7_000 + seed)),
    }];
    *package.tables.get_mut("imports").unwrap() = to_rows(&imports, true).unwrap();

    // The call chain from the tail: the last function returns its seeded
    // literal, every earlier function direct-calls its successor through the
    // exact reference with its required contract. The chain head (index 0)
    // is the selected entry.
    let mut functions: Vec<SemanticFunction> = Vec::with_capacity(n);
    let mut entry = String::new();
    for index in (0..n).rev() {
        let body = if index + 1 == n {
            scalar_body((seed as i64) + index as i64)
        } else {
            // The successor was pushed by the previous (higher-index)
            // iteration and sits at the end of the vector.
            let successor = functions.last().unwrap();
            call_body(&successor.impl_hash, &provided(index + 1))
        };
        let function = SemanticFunction::new(&signature, body, &provided(index), "", "").unwrap();
        if index == 0 {
            entry = function.impl_hash.clone();
        }
        functions.push(function);
    }
    {
        let table = package.tables.get_mut("functions").unwrap();
        for function in &functions {
            table.insert(
                function.impl_hash.clone(),
                serde_json::to_value(function).unwrap(),
            );
        }
    }

    // One exact structure revision and one static variable over it, so the
    // closure also carries the structure family and the explicit static
    // selection of a real publication.
    let declaration: Declaration = serde_json::from_value(json!({
        "name": "scale.Pair", "parents": [], "copy_policy": "copyable",
        "fields": [{"name": "first", "type": "I64"}, {"name": "second", "type": "I64"}],
    })).unwrap();
    let structure_row = exact_declaration_row(&declaration, |_| unreachable!()).unwrap();
    let structure = structure_row["struct_impl_hash"].as_str().unwrap().to_owned();
    package.tables.get_mut("structures").unwrap().insert(structure.clone(), structure_row);
    let call = pair_initializer(&mut package, &structure, &declaration);
    let static_hash = llmlang_spg::semantic_identity::static_revision_key(PACKAGE_NAME,
        "counter", &structure, &call,
    ).unwrap();
    package.tables.get_mut("static_variables").unwrap().insert(static_hash.clone(), json!({
        "name": "counter",
        "struct_impl_hash": structure, "canonical_initializer": call,
    }));

    Fixture { package, entry, interface, static_hash }
}

/// Project the publication once and stamp the version, bindings and exports
/// rows the stored package carries. The version row is self-verifying, so it
/// carries the exact canonical projection the closure produced.
fn stamp_publication(fixture: &mut Fixture) -> (SelectedManifest, String) {
    stamp_export(fixture, "llmlang_c_main")
}

fn stamp_export(fixture: &mut Fixture, symbol: &str) -> (SelectedManifest, String) {
    let graph = llmlang_spg::Graph::from_named_package(&fixture.package, Some(PACKAGE_NAME)).unwrap();
    let selection = PublicationSelection {
        entry_point: Some(fixture.entry.clone()),
        bindings: vec![FunctionBindingRoot {
            interface_hash: fixture.interface.clone(),
            arch: String::new(),
            os: String::new(),
            impl_hash: fixture.entry.clone(),
        }],
        exports: vec![ExportRoot {
            interface_hash: fixture.interface.clone(),
            declaration: json!({"abi": LINUX_X86_64_C_ABI, "symbol": symbol}),
        }],
        static_variables: vec![fixture.static_hash.clone()],
        ..PublicationSelection::default()
    };
    let manifest = selected_manifest_from_graph(&graph, &selection).unwrap();
    let version = manifest.version_hash().unwrap();
    fixture.package.tables.get_mut("versions").unwrap().insert(
        version.clone(),
        json!({"version_hash": version, "selected_manifest": manifest.projection().unwrap()}),
    );
    fixture.package.tables.get_mut("bindings").unwrap().insert(
        format!("{version}:{}::", fixture.interface),
        json!({
            "version_hash": version, "interface_hash": fixture.interface,
            "impl_hash": fixture.entry, "arch": "", "os": "",
        }),
    );
    fixture.package.tables.get_mut("exports").unwrap().insert(
        format!("{version}:{}", fixture.interface),
        json!({
            "version_hash": version, "interface_hash": fixture.interface,
            "declaration": {"abi": LINUX_X86_64_C_ABI, "symbol": symbol},
        }),
    );
    (manifest, version)
}

/// The measured scale pipeline over the four library surfaces plus the
/// package save/load pair. Returns the journal record; asserts correctness
/// and never time.
fn run_scale_surfaces(n: usize, seed: u64, revision: &str, mut stages: StageMeasurements) -> serde_json::Value {
    // Fixture authoring is setup, not a measured surface, but it is journaled
    // so the reported per-row costs stay interpretable.
    let mut fixture = stages.timed("fixture_authoring", || large_unified_fixture(n, seed));
    let (manifest, version) = stages.timed("fixture_stamp_publication", || {
        stamp_publication(&mut fixture)
    });

    // Surface 3: dependency closure — graph admission, the worklist
    // membership projection and the closure validation.
    let graph = stages.timed("graph_admission", || {
        llmlang_spg::Graph::from_named_package(&fixture.package, Some(PACKAGE_NAME)).unwrap()
    });
    let projected = stages.timed("closure_projection", || {
        let selection = PublicationSelection {
            entry_point: Some(fixture.entry.clone()),
            bindings: vec![FunctionBindingRoot {
                interface_hash: fixture.interface.clone(),
                arch: String::new(),
                os: String::new(),
                impl_hash: fixture.entry.clone(),
            }],
            exports: vec![ExportRoot {
                interface_hash: fixture.interface.clone(),
                declaration: json!({"abi": LINUX_X86_64_C_ABI, "symbol": "llmlang_c_main"}),
            }],
            static_variables: vec![fixture.static_hash.clone()],
            ..PublicationSelection::default()
        };
        selected_manifest_from_graph(&graph, &selection).unwrap()
    });
    stages.timed("closure_validation", || {
        validate_membership_closure(&graph, &projected).unwrap()
    });

    // Closure completeness: the single entry root must reach every function
    // of the chain plus the selection's explicit members.
    assert_eq!(projected.implementations.len(), n + 1, "the closure reaches the chain and constructor");
    assert_eq!(
        projected.projection().unwrap(),
        manifest.projection().unwrap(),
        "the stamped projection equals the re-projected closure",
    );
    // Every admitted contract row is a member: the n provided contracts
    // reached through the implementation edges, each also pinned as the
    // required contract of the incoming call, plus the constructor contract.
    assert_eq!(
        projected.contract_requests.len(),
        n + 1,
        "every admitted contract row is a member",
    );
    assert_eq!(projected.static_variables, vec![llmlang_spg::semantic_identity::static_revision(&fixture.static_hash).unwrap().1]);

    // Surface 2: VersionHash over the complete publication. The assert
    // checks stability and order independence, never the elapsed time.
    let computed = stages.timed("version_hash", || manifest.version_hash().unwrap());
    assert_eq!(computed, version, "the VersionHash re-derives from the projection");
    let mut shuffled = manifest.clone();
    shuffled.implementations.reverse();
    shuffled.interfaces.reverse();
    shuffled.contract_requests.reverse();
    assert_eq!(shuffled.version_hash().unwrap(), computed, "member order never moves the hash");

    // Surface 1: BodyIndex build and rebuild over the N + 1 admitted rows.
    let rows: &Rows = &fixture.package.tables["functions"];
    let index_a = stages.timed("body_index_build", || FunctionIndex::rebuild(rows).unwrap());
    let index_b = stages.timed("body_index_rebuild", || FunctionIndex::rebuild(rows).unwrap());
    assert_eq!(index_a, index_b, "the BodyIndex rebuilds to the identical index");
    // Every implementation stays a candidate under its own body hash after
    // the rebuild.
    for (key, row) in rows {
        let body = row["body_hash"].as_str().unwrap();
        assert!(
            index_a.candidates(body).any(|candidate| candidate == key),
            "the rebuilt index keeps the implementation under its body hash",
        );
    }

    // Surfaces 4 and 5: package save, load and row comparison.
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("scale");
    stages.timed("package_save", || {
        save(&path, &fixture.package, SaveOptions { write_text_dump: false }).unwrap()
    });
    let loaded = stages.timed("package_load", || {
        load(&path, &SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap()
    });
    stages.timed("package_equality", || {
        assert_eq!(loaded, fixture.package, "manifest and every row survive the round trip");
    });
    let reloaded_functions = loaded.tables["functions"].len();
    assert_eq!(reloaded_functions, n + 1);

    stages.finish(json!({
        "schema": 1,
        "suite": "library",
        "n": n,
        "seed": seed,
        "revision": revision,
        "peak_rss_kib_process": peak_rss_kib(),
    }), &path)
}

/// The default `cargo test` smoke: the full pipeline at a tiny scale with
/// every correctness assert exercised. Fast and stable; journals nothing
/// unless `LLMLANG_LARGE_SPG_RESULTS` is set.
#[test]
fn smoke_scale_pipeline_is_correct_at_small_n() {
    let record = run_scale_surfaces(12, 0, "smoke", StageMeasurements::default());
    let stages = record["stages_ns"].as_object().unwrap();
    for stage in [
        "fixture_authoring", "fixture_stamp_publication", "graph_admission",
        "closure_projection", "closure_validation", "version_hash",
        "body_index_build", "body_index_rebuild", "package_save", "package_load",
        "package_equality",
    ] {
        assert!(stages.contains_key(stage), "the stage {stage} is journaled");
    }
}

/// The ignored scale run the harness drives: one JSON Lines record per
/// invocation, parameterized through `LLMLANG_LARGE_SPG_N` (default 100) and
/// `LLMLANG_LARGE_SPG_SEED` (default 0). The revision string comes from
/// `LLMLANG_LARGE_SPG_REVISION` when the harness supplies it.
#[test]
#[ignore = "scale measurement: drive through draft/build/server/tests/large_spg_scale.py"]
fn large_spg_scale_surfaces() {
    let n = std::env::var("LLMLANG_LARGE_SPG_N")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(100);
    let seed = std::env::var("LLMLANG_LARGE_SPG_SEED")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let revision = std::env::var("LLMLANG_LARGE_SPG_REVISION").unwrap_or_else(|_| "unknown".into());
    let record = run_scale_surfaces(n, seed, &revision, StageMeasurements::from_env(11));
    journal(&record);
}

/// Determinism control, not a measurement: the same `(n, seed)` pair authors
/// the same package twice; a different seed moves every identity.
#[test]
fn fixture_generation_is_deterministic_per_seed() {
    let first = large_unified_fixture(16, 3);
    let second = large_unified_fixture(16, 3);
    assert_eq!(first.package.tables, second.package.tables);
    assert_eq!(first.entry, second.entry);
    let changed = large_unified_fixture(16, 4);
    assert_ne!(first.entry, changed.entry, "the seed moves the generated identities");
}

/// Independently count each nested length-delimited field of this fixture.
/// The only repeated hashes are the implementations and contract requests.
fn boundary_package(n: usize, contracts: usize, extra: usize, seed: u64) -> (Package, usize) {
    let mut fixture = chain_fixture(n, seed, contracts);
    let symbol = format!("llmlang_c_main{}", "x".repeat(extra));
    let (manifest, version) = stamp_export(&mut fixture, &symbol);
    assert_eq!(manifest.implementations.len(), n + 1);
    assert_eq!(manifest.contract_requests.len(), contracts + 1);

    // All tags in the selected manifest occupy one byte.
    let field = |len: usize| 1 + prost::length_delimiter_len(len) + len;
    let hash = field(version.len());
    let binding = field(2 * hash + 2 * field(0));
    let import = field(field("provider.pkg".len()) + field("native_package".len()));
    let export = field(hash + field(field(LINUX_X86_64_C_ABI.len()) + field(symbol.len())));
    let selection = field(manifest.profile.len()) + (n + 1) * hash + hash + binding + import + export
        + hash + field(field("counter".len()) + hash) // structure and selected static
        + (contracts + 1) * field(hash) + field(hash); // requests and entry-point root
    (fixture.package, hash + field(selection))
}

/// The function counts are specific to these chains. Varying only the
/// export name also tests the last accepted byte and the first rejected byte.
#[test]
#[ignore = "U135 full-size storage checks, independent of the timing harness"]
fn version_record_boundary() {
    const LIMIT: usize = 1 << 20;
    let seed = std::env::var("LLMLANG_LARGE_SPG_SEED")
        .map_or(4, |value| value.parse::<u64>().expect("integer seed"));
    for (last, next) in [
        ((7_819, 7_819, 0), (7_820, 7_820, 0)),
        ((15_874, 1, 0), (15_875, 1, 0)),
        ((7_819, 7_819, 61), (7_819, 7_819, 62)),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("saved");
        let (good, raw) = boundary_package(last.0, last.1, last.2, seed);
        assert!(raw <= LIMIT);
        save(&path, &good, SaveOptions { write_text_dump: false }).unwrap();
        // Eight bytes of magic and a four-byte compressed length precede
        // the uncompressed length field of the single VERSIONS frame.
        let dump = std::fs::read(path.join("versions.dump")).unwrap();
        assert_eq!(u32::from_le_bytes(dump[12..16].try_into().unwrap()) as usize, raw);
        let version = good.tables["versions"].keys().next().unwrap();

        let rejected = directory.path().join("rejected");
        let (bad, oversized) = boundary_package(next.0, next.1, next.2, seed);
        assert!(oversized > LIMIT);
        if last.0 == next.0 {
            assert_eq!((raw, oversized), (LIMIT, LIMIT + 1));
        }
        let error = save(&rejected, &bad, SaveOptions { write_text_dump: false }).unwrap_err();
        assert_eq!(error.to_string(), "record exceeds byte limit");
        assert!(!rejected.exists());
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1, "no staging residue");

        let loaded = load(&path, &SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap();
        assert_eq!(loaded, good);
        println!("{}", json!({
            "seed": seed, "version_hash": version,
            "saved": {"functions": last.0 + 1, "contracts": last.1 + 1, "suffix_bytes": last.2, "raw_bytes": raw},
            "rejected": {"functions": next.0 + 1, "contracts": next.1 + 1, "suffix_bytes": next.2, "raw_bytes": oversized},
        }));
    }
}

/// Hold the implementation graph fixed while increasing the number of
/// published interfaces, bindings and exports. Time only explicit closure
/// validation on the admitted graph. This in-memory test bypasses no
/// admission step and makes no claim that a large version fits one dump row.
#[test]
#[ignore = "U135 scaling of version-stamped tuples"]
fn many_version_stamped_bindings() {
    let n = std::env::var("LLMLANG_LARGE_SPG_N")
        .map_or(100, |value| value.parse::<usize>().expect("integer count"));
    assert!(n >= 2);
    let Fixture { mut package, entry, interface, .. } = large_unified_fixture(2, 4);
    let interfaces = package.tables.get_mut("interfaces").unwrap();
    let prototype = interfaces.remove(&interface).unwrap();
    let contract = prototype["public_contract_hash"].as_str().unwrap();
    let signature = prototype["function_signature_hash"].as_str().unwrap();
    let mut selection = PublicationSelection::default();
    for index in 0..n {
        let name = format!("scale.api_{index}");
        let hash = llmlang_spg::semantic_identity::interface_hash(&name, contract, signature).unwrap();
        let mut row = prototype.clone();
        row["name"] = json!(name);
        row["interface_hash"] = json!(hash);
        interfaces.insert(hash.clone(), row);
        selection.bindings.push(FunctionBindingRoot {
            interface_hash: hash.clone(), arch: String::new(), os: String::new(), impl_hash: entry.clone(),
        });
        selection.exports.push(ExportRoot {
            interface_hash: hash,
            declaration: json!({"abi": LINUX_X86_64_C_ABI, "symbol": format!("llmlang_c_api_{index}")}),
        });
    }

    let graph = llmlang_spg::Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap();
    let mut manifest = selected_manifest_from_graph(&graph, &selection).unwrap();
    assert_eq!(manifest.interfaces.len(), n);
    assert_eq!(manifest.implementations.len(), 2);
    let version = manifest.version_hash().unwrap();
    package.tables.get_mut("versions").unwrap().insert(
        version.clone(),
        json!({"version_hash": version, "selected_manifest": manifest.projection().unwrap()}),
    );
    for binding in &selection.bindings {
        let row = json!({
            "version_hash": version, "interface_hash": binding.interface_hash,
            "impl_hash": binding.impl_hash, "arch": "", "os": "",
        });
        package.tables.get_mut("bindings").unwrap()
            .insert(format!("{version}:{}::", binding.interface_hash), row);
    }
    for export in &selection.exports {
        package.tables.get_mut("exports").unwrap().insert(
            format!("{version}:{}", export.interface_hash),
            json!({"version_hash": version, "interface_hash": export.interface_hash, "declaration": export.declaration}),
        );
    }

    let graph = llmlang_spg::Graph::from_named_package(&package, Some(PACKAGE_NAME)).unwrap();
    manifest.bindings.reverse();
    manifest.exports.reverse();
    assert_eq!(manifest.version_hash().unwrap(), version);
    let start = Instant::now();
    validate_membership_closure(&graph, &manifest).unwrap();
    let elapsed = start.elapsed().as_nanos();
    println!("{}", json!({"n": n, "version_hash": version, "closure_validation_ns": elapsed}));

    let omitted = manifest.bindings.pop().unwrap();
    let error = validate_membership_closure(&graph, &manifest).unwrap_err();
    assert!(error.to_string().contains("is not claimed by the manifest"), "{error}");
    manifest.bindings.push(omitted);
    manifest.exports[0].declaration.symbol.push_str("_other");
    let error = validate_membership_closure(&graph, &manifest).unwrap_err();
    assert!(error.to_string().contains("is not stamped by a version-stamped export row"), "{error}");
}
