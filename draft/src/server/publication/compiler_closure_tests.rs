//! Negative ADR-076 diagnostic over the actual maintained selections.
//! A hosted target graph supplies no source-emission profile evidence.
use super::*;

#[test]
#[ignore = "full maintained compiler and provider imports, run explicitly with --ignored --nocapture"]
fn maintained_compiler_closure() -> Result<()> {
    let draft = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let catalog: Value = serde_json::from_slice(&std::fs::read(
        draft.join("build/server/tests/fixtures/maintained_feature_profiles.json"),
    )?)?;
    for profile in ["linux-framing", "linux-descriptor-bootstrap"] {
        eprintln!("loading {profile}");
        let state = crate::tests::private_state_directory();
        let mut server = Server::open(state.path())?;
        let compiler = "bootstrap_rust_compiller";
        for path in catalog["profiles"][profile].as_array().unwrap() {
            let path = path.as_str().unwrap();
            let name = path.rsplit('/').next().unwrap();
            if !matches!(name, "builtin" | "syscalls" | "stdlib") && name != compiler {
                continue;
            }
            eprintln!("import {name}");
            let published = server.import(&draft.join(path))?;
            assert_eq!(published["version_hash"], catalog["pins"][path]);
        }
        eprintln!("inspect {profile}");
        let inspection = server.call(
            "inspect_spg",
            json!({"package_name":compiler,"table":"function_features"}),
        )?;
        let program = &server.state.snapshots[&format!("unified:{compiler}")];
        let target = crate::native::LINUX_X86_64;
        eprintln!("walk {profile}");
        let views = Views::new(&server, program);
        let members =
            views.during(|| lifecycle_members_in(&server, program, target, None, Some(&views)))?;
        eprintln!("index {profile}");
        let graph = members.capability_graph(&server, program, target, true)?;
        let inventory = &graph["inventory"];
        let mut unknown = BTreeMap::new();
        let mut selected = BTreeSet::new();
        let mut counts = BTreeMap::new();
        for (key, owner) in inventory["owners"].as_object().unwrap() {
            let functions = owner["functions"].as_object().unwrap();
            counts.insert(key, functions.len());
            for (id, summary) in functions {
                assert_eq!(&summary["impl_hash"], id);
                let package = key.split_once('[').unwrap().0;
                selected.insert((package.to_owned(), id.clone()));
                if summary["status"] != "complete" {
                    assert!(summary["direct_features"].is_null());
                    unknown.insert(format!("{key}/{id}"), summary["diagnostics"].clone());
                }
            }
        }
        assert_eq!(selected, members.selected_functions);
        let calls = &inspection["call_graph"];
        let labels = calls["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|node| {
                (
                    node["package"].as_str().unwrap().to_owned(),
                    node["id"].as_str().unwrap().to_owned(),
                )
            })
            .collect::<BTreeSet<_>>();
        let additional = selected.difference(&labels).collect::<Vec<_>>();
        let missing = labels.difference(&selected).collect::<Vec<_>>();
        let known = inventory["known_features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f.as_str().unwrap())
            .collect::<BTreeSet<_>>();
        // ADR-076 supplies a minimum for both routes, not their actual allowances.
        let minimum = BTreeSet::from(["lang.type.i64", "lang.type.u64"]);
        let beyond_minimum = known.difference(&minimum).copied().collect::<Vec<_>>();
        let mut routes = BTreeMap::new();
        for route in ["c-lang", "rust-lang"] {
            let scope = ("", route);
            let entry = publication_entry(program, scope)?;
            let matches = program.tables["bindings"]
                .values()
                .filter(|b| {
                    llmlang_spg::target_matches(llmlang_spg::target_scope(b).unwrap(), scope)
                })
                .count();
            routes.insert(route,json!({"matching_bindings":matches,"entry":entry,"registered":llmlang_spg::valid_binding_target("",route)}));
            assert!(entry.is_none());
        }
        println!(
            "{} {}",
            profile,
            json!({"digest":graph["digest"],"counts":counts,"known":known,
            "unknown":unknown,"beyond_minimum":beyond_minimum,"routes":routes,"bindings":members.bindings.len(),
            "extra":additional,"missing":missing,"edges":calls["edges"].as_array().unwrap().len(),
            "initialization":inventory["initialization"],"lifecycle":members.has_lifecycle(),
            "callbacks":members.callbacks.0.len(),"foreign":members.foreign.len()})
        );
        assert_eq!(counts[&format!("{compiler}[candidate]")], 35);
        assert!(minimum.is_subset(&known));
        assert_eq!(beyond_minimum, ["lang.cleanup"]);
        assert_eq!(selected.len(), 50);
        assert_eq!(unknown.len(), 8);
        assert_eq!(additional.len(), 5);
        assert!(missing.is_empty());
    }
    Ok(())
}

#[test]
fn maintained_framing_bitwise_features() -> Result<()> {
    let packages = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    for path in [
        "bootstrap_spg_framing",
        "profiles/linux-descriptor-bootstrap/bootstrap_spg_framing",
    ] {
        let (framing, _) = Server::load_snapshot(&packages.join(path))?;
        let index = framing.feature_index()?;
        for (name, expected) in [
            // Decimal formatting transfers the output vector to its caller.
            ("bootstrap_spg_framing.helper_4c2f", vec!["lang.type.u64"]),
            // Escaping abandons the first vector on the invalid-input exit.
            (
                "bootstrap_spg_framing.helper_8506",
                vec!["lang.cleanup", "lang.type.u64"],
            ),
        ] {
            let binding = framing.tables["bindings"]
                .values()
                .find(|binding| {
                    let key = binding["interface_hash"].as_str().unwrap();
                    framing.tables["interfaces"][key]["name"] == name
                })
                .unwrap();
            let row = index
                .rows()
                .values()
                .find(|r| binding["impl_hash"] == r.impl_hash)
                .unwrap();
            assert_eq!(row.direct_features.as_ref().unwrap(), &expected, "{name}");
        }
    }
    Ok(())
}

#[test]
fn maintained_provider_features() -> Result<()> {
    let packages = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/profiles");
    for profile in ["linux-framing", "linux-descriptor-bootstrap"] {
        let (program, _) = Server::load_snapshot(&packages.join(profile).join("stdlib"))?;
        let index = program.feature_index()?;
        let implementation = |name: &str| {
            let binding = program.tables["bindings"]
                .values()
                .find(|binding| {
                    let key = binding["interface_hash"].as_str().unwrap();
                    program.tables["interfaces"][key]["name"] == name
                })
                .unwrap();
            binding["impl_hash"].as_str().unwrap().to_owned()
        };
        let signed = "lang.type.i64";
        let unsigned = "lang.type.u64";
        for (name, expected) in [
            ("stdlib.append_bytes", Some(vec![unsigned])),
            ("stdlib.File.dispose", Some(vec![signed])),
            (
                "stdlib.io.stdin",
                Some(vec!["lang.cleanup", signed, unsigned]),
            ),
            (
                "stdlib.io.stdout",
                Some(vec!["lang.cleanup", signed, unsigned]),
            ),
            ("stdlib.io.read", Some(vec![signed, unsigned])),
            ("stdlib.io.write", Some(vec![signed, unsigned])),
            ("stdlib.io.write_all", Some(vec![unsigned])),
            ("stdlib.extend_from_slice", None),
            ("stdlib.to_vec", None),
        ] {
            let id = implementation(name);
            let row = index.rows().values().find(|r| r.impl_hash == id).unwrap();
            assert_eq!(
                row.direct_features
                    .as_ref()
                    .map(|v| v.iter().map(String::as_str).collect::<Vec<_>>()),
                expected,
                "{profile}/{name}"
            );
        }

        // Keep the original function row intact and withhold its referenced
        // declaration or writer. No prior partial flags may escape.
        for (table, target, absent) in [
            ("structures", "stdlib.io.read", None),
            (
                "functions",
                "stdlib.io.write_all",
                Some(implementation("stdlib.io.write")),
            ),
        ] {
            let mut partial = program.clone();
            let rows = partial.tables.get_mut(table).unwrap();
            if let Some(pin) = absent {
                assert!(rows.remove(&pin).is_some());
            } else {
                rows.clear();
            }
            let result = crate::dependency_upgrade::effects::projection(
                &partial,
                &[implementation(target)],
            )?;
            assert_eq!(result.len(), 1);
            assert_eq!(result[0].status, "incomplete");
            assert!(result[0].direct_features.is_none());
            assert!(!result[0].diagnostics.is_empty());
        }
    }
    Ok(())
}
