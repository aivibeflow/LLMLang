use super::*;

#[test]
fn historical_float_bindings_round_trip_from_libm() {
    check_libm(&["is_nan_f32", "is_nan_f64"], ("", ""), None);
}

#[test]
fn historical_simd_bindings_round_trip_from_libm() {
    check_libm(
        &[
            "simd_load_u8x16",
            "simd_load_i16x8",
            "simd_load_i32x4",
            "simd_store_u8x16",
            "simd_store_i16x8",
            "simd_store_i32x4",
            "simd_splat_u8x16",
            "simd_splat_i16x8",
            "simd_splat_i32x4",
            "simd_shuffle_i32x4",
            "simd_shufps_bits_i32x4",
        ],
        ("x86_64", "linux"),
        None,
    );
}

#[test]
fn historical_simd_hardware_does_not_gain_builtin_ownership() {
    check_libm(
        &[
            "simd_add_wrap_u8x16",
            "simd_add_wrap_i16x8",
            "simd_add_wrap_i32x4",
            "simd_add_sat_u8x16",
            "simd_add_sat_i16x8",
            "simd_crc32c_u32",
            "simd_extrq_u64",
            "simd_haddpd_bits_i32x4",
        ],
        ("x86_64", "linux"),
        Some("raw register assembly and capability queries require package builtin"),
    );
}

// Development rehearsal only (ADR-079). Keep the original row identities
// and target scopes, then compare to independent current authoring.
fn check_libm(names: &[&str], (arch, os): (&str, &str), refusal: Option<&str>) {
    let directory = private_state_directory();
    let root = directory.path();
    let draft = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (archive, _) = Server::load_snapshot(&draft.join("packages/libm")).unwrap();
    let archive_view = archive.package();
    let mut independent = BTreeMap::new();
    if !arch.is_empty() && refusal.is_none() {
        independent.extend(simd_projection::compare(&archive_view).unwrap());
    }
    let mut operations = Vec::new();
    let mut originals = BTreeMap::new();
    for &name in names {
        let (interface, _) = archive.tables["interfaces"]
            .iter()
            .find(|(_, row)| row["name"] == format!("libm.{name}"))
            .unwrap();
        let binding = archive.tables["bindings"]
            .values()
            .find(|row| {
                row["interface_hash"] == *interface && row["arch"] == arch && row["os"] == os
            })
            .unwrap();
        let key = binding["impl_hash"].as_str().unwrap();
        let row = &archive.tables["functions"][key];
        let signature = &archive.tables["function_signatures"]
            [row["function_signature_hash"].as_str().unwrap()];
        let api = format!("api_{name}");
        operations.extend([
            json!({"op":"put_interface","id":api,"name":format!("libm.{name}"),
                "public_contract":{"local":"plain"}}),
            json!({"op":"put_function","id":name,"signature":signature["function_signature_content"],
                "arch":arch,"os":os,"canonical_body":row["canonical_body"],"provided_contract":{"local":"plain"}}),
            json!({"op":"bind","interface":{"local":api},"implementation":{"local":name},
                "expected_implementation":null,"arch":arch,"os":os}),
        ]);
        originals.insert(key.to_owned(), row);
    }
    let mut server = Server::open_with_store(root, StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "libm", &[], &operations);
    for (key, row) in &originals {
        assert_eq!(&package.tables["functions"][key], *row);
    }
    let original_path = server.package_path(&package).unwrap();
    let old = publish_fixture(&mut server, package);
    seal_fixture(&server);
    drop(server);
    let before = digest_tree(&original_path);
    let state = file_digest(&root.join("state.json"));
    let outcome = Server::migrate_unified_copy(root, None, None);
    if let Some(message) = refusal {
        assert_eq!(outcome.unwrap_err().message, message);
        assert_nothing_written(root, &state);
        assert_eq!(digest_tree(&original_path), before);
        return;
    }
    let report = outcome.unwrap();
    let new = mapped_key(&report, &old);
    let reopened = Server::open_with_store(root, StateStore::Json).unwrap();
    let program = &reopened.state.snapshots[&new];
    let path = reopened.package_path(program).unwrap();
    let (loaded, key) = Server::load_snapshot(&path).unwrap();
    assert_eq!(key, new);
    assert_eq!(loaded.tables["functions"], program.tables["functions"]);
    assert_eq!(digest_tree(&original_path), before);
    let view = loaded.package();
    let mapping: Value = read_object(&root.join(MAPPING_FILE)).unwrap();
    let records = mapping["packages"][0]["functions"].as_array().unwrap();
    assert_eq!(records.len(), names.len());
    let mut authored = reopened.state.snapshots[&old]
        .package()
        .as_unified_profile()
        .unwrap();
    authored.tables.get_mut("functions").unwrap().clear();
    for (old_impl, original) in originals {
        let mapped = mapping_impl(root, &old_impl);
        let row = &loaded.tables["functions"][&mapped];
        assert_ne!(old_impl, mapped);
        for field in [
            "arch",
            "os",
            "provided_contract_hash",
            "function_signature_hash",
        ] {
            assert_eq!(row[field], original[field]);
        }
        let identity =
            llmlang_spg::semantic_identity::SemanticFunction::from_row(&mapped, row).unwrap();
        assert!(records
            .iter()
            .any(|r| r["old_impl_hash"] == old_impl && r["new_body_hash"] == identity.body_hash));
        assert!(loaded.tables["bindings"]
            .values()
            .any(|r| r["impl_hash"] == mapped));
        if !independent.is_empty() {
            let (emitted, parsed) = &independent[&old_impl];
            assert_eq!(emitted, parsed);
            assert_eq!(emitted, &identity.body_hash);
        }
        let signature = archive_view.function_signature(original).unwrap();
        let current =
            size_spelling::restamp_source(original["canonical_body"].as_str().unwrap()).unwrap();
        let expected = changes::put_unified_function(
            "libm",
            &mut authored,
            &signature,
            &json!(current),
            false,
            original["provided_contract_hash"].as_str().unwrap(),
            (arch, os),
        )
        .unwrap();
        assert_eq!(expected, mapped);
        assert_eq!(authored.tables["functions"][&expected], *row);
        if unified_float::source(row).is_some() {
            assert_eq!(unified_float::references(&view, row).unwrap(), json!([]));
        }
    }
    let resaved = root.join("numeric-roundtrip");
    llmlang_spg::save(
        &resaved,
        &view,
        SaveOptions {
            write_text_dump: false,
        },
    )
    .unwrap();
    assert_eq!(
        fs::read(path.join("functions.dump")).unwrap(),
        fs::read(resaved.join("functions.dump")).unwrap()
    );
}

// An exact pin must see the converted local row, and its required contract
// must still match. Empty contracts cannot certify call compatibility.
#[test]
fn historical_float_call_rebinds_before_reverification() {
    for wrong_contract in [false, true] {
        let directory = private_state_directory();
        let root = directory.path();
        let mut server = Server::open_with_store(root, StateStore::Json).unwrap();
        let package = author_fixture(
            &mut server,
            "float_consumer",
            &[],
            &[
                json!({"op":"put_function","id":"scale","signature":"(sample: F64) -> F64",
                "canonical_body":"{ sample * 0.5 }","provided_contract":{"local":"plain"}}),
                json!({"op":"put_function","id":"client","signature":"(reading: F64) -> F64",
                "canonical_body":"{ reading }","provided_contract":{"local":"plain"}}),
            ],
        );
        let (callee, row) = package.tables["functions"]
            .iter()
            .find(|(_, row)| row["canonical_body"] == "{ sample * 0.5 }")
            .unwrap();
        let caller = package.tables["functions"]
            .keys()
            .find(|key| *key != callee)
            .unwrap()
            .clone();
        let required = if wrong_contract {
            "1".repeat(64)
        } else {
            row["provided_contract_hash"].as_str().unwrap().to_owned()
        };
        let source = format!(r#"{{ call("{callee}", "{required}", reading) }}"#);
        let callee = callee.clone();
        let (program, caller) = rebody_fixture(package, &caller, source, ("x86_64", "linux"));
        if !wrong_contract {
            // Inspect the staged result before the mandatory proof gate
            // discards it. Rebuild the exact edge from persisted named text.
            let historical = program.package();
            let mut candidate = program.package().as_unified_profile().unwrap();
            let mut mapped = IdentityMap::new();
            for key in [&callee, &caller] {
                let row = &historical.tables["functions"][key];
                let pins =
                    upgrade::exact_call_pins(row["canonical_body"].as_str().unwrap()).unwrap();
                let (new, _, _) = convert_local_source_body(
                    &program.manifest,
                    &RunCatalog::default(),
                    &mapped,
                    &historical,
                    &mut candidate,
                    key,
                    row,
                    &pins,
                )
                .unwrap();
                mapped.insert(key.clone(), new);
            }
            let row = &candidate.tables["functions"][&mapped[&caller]];
            assert_eq!(llmlang_spg::target_scope(row).unwrap(), ("x86_64", "linux"));
            assert_eq!(
                unified_float::references(&candidate, row).unwrap(),
                json!([{"callee_impl_hash":mapped[&callee],"required_contract_hash":required}])
            );
            assert!(!row.to_string().contains(&callee));
        }
        publish_fixture(&mut server, program);
        seal_fixture(&server);
        drop(server);
        let state = file_digest(&root.join("state.json"));
        let error = Server::migrate_unified_copy(root, None, None).unwrap_err();
        if wrong_contract {
            assert!(
                error.message.contains("unresolved exact float call"),
                "{error}"
            );
        } else {
            assert!(
                error.message.starts_with("mandatory obligation ")
                    && error.message.ends_with(" is UNVERIFIED"),
                "{error}"
            );
        }
        assert_nothing_written(root, &state);
    }
}

#[test]
fn historical_simd_fallback_requires_binding_correspondence() {
    let draft = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (archive, _) = Server::load_snapshot(&draft.join("packages/libm")).unwrap();
    let historical = archive.package();
    let mut staged = archive.package();
    staged.manifest.dependencies.clear();
    let mut candidate = staged.as_unified_profile().unwrap();
    for name in ["libm.simd_mul_wrap_i32x4", "libm.simd_pshufb_u8x16"] {
        let interface = archive.tables["interfaces"]
            .iter()
            .find(|(_, r)| r["name"] == name)
            .unwrap()
            .0;
        let binding = archive.tables["bindings"]
            .values()
            .find(|r| {
                r["interface_hash"] == *interface && r["arch"] == "x86_64" && r["os"] == "linux"
            })
            .unwrap();
        let key = binding["impl_hash"].as_str().unwrap();
        let row = &historical.tables["functions"][key];
        let pins = upgrade::exact_call_pins(row["canonical_body"].as_str().unwrap()).unwrap();
        let error = convert_local_source_body(
            &archive.manifest,
            &RunCatalog::default(),
            &IdentityMap::new(),
            &historical,
            &mut candidate,
            key,
            row,
            &pins,
        )
        .unwrap_err();
        assert!(
            error
                .message
                .contains("SIMD call without binding correspondence"),
            "{error}"
        );
        assert_eq!(
            candidate.tables["functions"],
            historical.tables["functions"]
        );
    }
}

#[test]
fn historical_size_casts_preserve_other_tokens() {
    let source = r#"{ let Usize = "as Usize"; /* Usize */ lanes[(x as Usize) as Usize] }"#;
    assert_eq!(
        restamp_size_casts(source).unwrap(),
        r#"{ let Usize = "as Usize"; /* Usize */ lanes[(x as USize) as USize] }"#
    );
    assert!(restamp_size_casts("{ lanes[x as USize] }").is_err());
}
