fn surfaces(
    package: &llmlang_spg::Package,
    manifest: &SelectedManifest,
    version: &str,
    stages: &mut StageMeasurements,
) {
    use llmlang_spg::{
        graph_membership::validate_membership_closure, save, semantic_identity::FunctionIndex,
        Graph, SaveOptions,
    };
    let dir = tempfile::tempdir().unwrap();
    let rows = &package.tables["functions"];
    for (build, rebuild, admission, closure, hash, publish, resolve) in [
        ("build", "rebuild", "graph", "closure", "hash", "publish", "resolve"),
        ("build2", "rebuild2", "graph2", "closure2", "hash2", "publish2", "resolve2"),
    ] {
        let first = stages.timed(build, || FunctionIndex::rebuild(rows).unwrap());
        let second = stages.timed(rebuild, || FunctionIndex::rebuild(rows).unwrap());
        assert_eq!(first, second);
        for (key, row) in rows {
            assert!(second.candidates(row["body_hash"].as_str().unwrap()).any(|k| k == key));
        }
        let graph = stages.timed(admission, || {
            Graph::from_named_package(package, Some(PACKAGE_NAME)).unwrap()
        });
        stages.timed(closure, || validate_membership_closure(&graph, manifest).unwrap());
        assert_eq!(stages.timed(hash, || manifest.version_hash().unwrap()), version);
        let path = dir.path().join(publish);
        stages.timed(publish, || {
            save(&path, package, SaveOptions { write_text_dump: false }).unwrap()
        });
        let loaded = stages.timed(resolve, || {
            let loaded = load(&path, &SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap();
            let selected: SelectedManifest = serde_json::from_value(
                loaded.tables["versions"][version]["selected_manifest"].clone(),
            ).unwrap();
            assert_eq!(selected.version_hash().unwrap(), version);
            loaded
        });
        assert_eq!(&loaded, package);
    }
}
