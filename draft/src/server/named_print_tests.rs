//! Rebuild each function table from its named sources, then reprint each fresh row.
use super::*;

#[test]
fn dispatch_ignores_literal_and_comment_contents() {
    let source = r##"{
        /* try_arithmetic */ outer(inner(b"total_scalar write_all"));
        // syscalls::write
        emit(r#"release total_scalar"#);
    }"##;
    assert_eq!(
        dispatch_identifiers(source).unwrap().calls,
        BTreeSet::from(["outer".to_owned(), "inner".to_owned(), "emit".to_owned()])
    );
    let locals = dispatch_identifiers(
        "{ let try_arithmetic = total_scalar; let write_all = try_arithmetic; let call = as_c_str;
           let asm_reg_u32 = asm_xmm_u64; let libc_task_errno_slot = call;
           let write = EINTR; let try_values = write; }",
    ).unwrap();
    assert!(locals.names.contains("EINTR"));
    assert!(locals.calls.is_empty());
    let found = dispatch_identifiers(
        "{ stdio::write_all(try_arithmetic(total_scalar({}))); call(slice::as_c_str(bytes));
           asm_reg_u32(asm_xmm_u64 /* trivia */ ()); builtin::libc_task_errno_slot();
           allocation :: try_values(n); os::syscalls::write(data); }",
    ).unwrap();
    assert_eq!(found.calls, BTreeSet::from([
        "stdio::write_all".into(), "try_arithmetic".into(), "total_scalar".into(), "call".into(),
        "slice::as_c_str".into(), "asm_reg_u32".into(), "asm_xmm_u64".into(),
        "builtin::libc_task_errno_slot".into(), "allocation::try_values".into(),
        "os::syscalls::write".into(),
    ]));
    assert!(found.calls_named("write"));
    let signature = "(x_asm_xmm_u64: U64) -> U64";
    for body in ["{ return x_asm_xmm_u64; }", "{ return other::asm_xmm_u64(); }"] {
        assert!(!llmlang_spg::named_function_text::simd::recognizes(signature, body));
    }
}

fn reprint(
    server: Option<&crate::Server>,
    program: &crate::Program,
    package: &mut Package,
    row: &Value,
    trial: &str,
) -> Result<String> {
    let signature = package.function_signature(row).map_err(crate::validation)?;
    let provided = row["provided_contract_hash"].as_str().unwrap();
    let scope = (row["arch"].as_str().unwrap(), row["os"].as_str().unwrap());
    let trial = json!(trial);
    if let Some(declaration) = unified_foreign_body(&trial)? {
        put_unified_foreign_declaration(package, &signature, declaration, provided, scope)
    } else {
        put_unified_function(
            &program.name, package, &signature, &trial, server.map(|s| (s, program)), provided, scope,
        )
    }
}

#[test]
fn profile_named_reauthor() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(corpus)
        .unwrap()
        .join()
        .unwrap();
}

// Use the archived call graph only to order local definitions. A pin
// embedded in a byte literal is not a call. Hosted worker references
// can instead be resolved by name and leave no literal pin in source.
fn local_order(program: &crate::Program) -> Vec<(&String, &Value)> {
    let functions = &program.tables["functions"];
    let mut pending: BTreeMap<_, BTreeSet<&str>> = functions.keys()
        .map(|pin| (pin.as_str(), BTreeSet::new())).collect();
    for edge in program.tables["verification_obligations"].values()
        .filter(|row| row["kind"] == "call_compatibility")
    {
        let caller = edge["caller_impl_hash"].as_str().unwrap();
        let callee = edge["callee_impl_hash"].as_str().unwrap();
        if functions.contains_key(callee) {
            pending.get_mut(caller).unwrap().insert(callee);
        }
    }
    let mut order = Vec::with_capacity(pending.len());
    while !pending.is_empty() {
        let pin = pending.iter().find_map(|(&id, calls)| calls.is_empty().then_some(id))
            .unwrap_or_else(|| panic!("cyclic local calls in {}: {pending:?}", program.name));
        pending.remove(pin);
        for calls in pending.values_mut() {
            calls.remove(pin);
        }
        order.push(functions.get_key_value(pin).unwrap());
    }
    order
}

fn corpus() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let inventory: Value = serde_json::from_str(include_str!(
        "../../build/server/tests/fixtures/maintained_feature_profiles.json"
    )).unwrap();
    let active: Value = serde_json::from_str(include_str!(
        "../../build/server/tests/fixtures/active_named_profiles.json"
    )).unwrap();
    let selections = active.as_object().unwrap();
    let paths = inventory["profiles"]["current"].as_array().unwrap();
    let pins = inventory["pins"].as_object().unwrap();
    assert!(!pins.is_empty());
    assert_eq!(paths.len(), pins.len());
    let mut visited = BTreeSet::new();
    for path in paths {
        let path = path.as_str().unwrap();
        assert!(visited.insert(path), "duplicate selection: {path}");
        assert_eq!(selections[path]["version"], pins[path], "{path}");
    }

    // Include the hosted fixtures as well as all current products. A duplicate
    // put could reuse a stored row, so start with empty function and evidence tables.
    let mut failures = Vec::new();
    let mut checked_validator = false;
    let state = crate::tests::private_state_directory();
    let mut server = crate::Server::open(state.path()).unwrap();
    let mut snapshots = std::collections::BTreeMap::new();
    // Hosted fixtures can have their own revision of a current slot.
    // Only the current inventory forms a single import selection.
    for &path in &visited {
        let (program, id) = crate::Server::load_snapshot(&root.join(path))
            .unwrap_or_else(|e| panic!("cannot restore {path}: {e}"));
        assert_eq!(pins[path], crate::Server::unified_version_hash(&program).unwrap());
        server.state.activate(&id, program);
        snapshots.insert(path, id);
    }
    'catalog: for (path, selection) in selections {
        let fixture;
        let (providers, program) = if let Some(id) = snapshots.get(path.as_str()) {
            (Some(&server), &server.state.snapshots[id])
        } else {
            fixture = crate::Server::load_snapshot(&root.join(path)).unwrap().0;
            (None, &fixture)
        };
        let mut package = program.package();
        let functions = &program.tables["functions"];
        assert_eq!(crate::Server::unified_version_hash(program).unwrap(), selection["version"].as_str().unwrap(), "{path}");
        assert!(!functions.is_empty(), "{path}");
        assert_eq!(functions.len() as u64, selection["rows"].as_u64().unwrap(), "{path}");
        for table in ["functions", "verification_runs", "verification_obligations"] {
            package.tables.get_mut(table).unwrap().clear();
        }
        for (pin, row) in local_order(program) {
            let source = row["named_text"]["text"].as_str().unwrap();
            let signature = package.function_signature(row).unwrap();
            let signature_hash = row["function_signature_hash"].as_str().unwrap();
            let stored = &program.tables["function_signatures"][signature_hash];
            assert_eq!(
                llmlang_spg::function_signature_text(&signature.typed).unwrap(),
                stored["function_signature_content"],
                "{path} {pin}"
            );
            // The alternate spelling comes from the original token tree. Never
            // reconstruct presentation names from normalized binding IDs.
            let stream = source.parse::<TokenStream>().unwrap();
            // Quoted bootstrap protocol bytes are opaque to the type checker.
            if source.contains("Usize") || source.contains("ISize") {
                assert!(path.ends_with("/bootstrap_rust_compiller"), "{path} {pin}");
                let mut names = Vec::new();
                identifiers(stream.clone(), &mut names);
                assert!(!names.iter().any(|n| n == "Usize" || n == "ISize"), "{path} {pin}");
            }
            let tokens = stream.to_string();
            let decorated = match tokens.strip_prefix('{') {
                Some(body) => format!("{{ /* replay */ {body}"),
                None => tokens.clone(),
            };
            let mut trial = format!("/* calculator_ops write_all total_scalar try_arithmetic */\r\n{decorated}\t");
            for pass in 0..2 {
                assert_eq!(trial.parse::<TokenStream>().unwrap().to_string(), tokens);
                if pass == 1 {
                    let removed = package.tables.get_mut("functions").unwrap().remove(pin);
                    assert_eq!(removed.as_ref(), Some(row));
                }
                assert!(!package.tables["functions"].contains_key(pin));
                if pass == 0 && crate::unified_source::is_empty_sequence(row) {
                    // Reprinting an archive must not enable new direct length calls.
                    let mut absent = program.clone();
                    absent.tables.get_mut("functions").unwrap().remove(pin);
                    let mut stale = program.clone();
                    stale.tables.get_mut("functions").unwrap().get_mut(pin).unwrap()["body_hash"] =
                        json!("ff".repeat(32));
                    for invalid in [&absent, &stale] {
                        let mut isolated = package.clone();
                        assert!(reprint(providers, invalid, &mut isolated, row, &trial).is_err());
                        assert!(!isolated.tables["functions"].contains_key(pin));
                    }
                }
                if pass == 0 && row["canonical_body"]["body"]["kind"] == "file_write_all" {
                    // A literal pin cannot stand in for an absent local writer.
                    let mut unbound = package.clone();
                    let writer = &row["canonical_body"]["body"]["writer"]["reference"]["impl_hash"];
                    let bindings = unbound.tables.get_mut("bindings").unwrap();
                    let before = bindings.len();
                    bindings.retain(|_, binding| &binding["impl_hash"] != writer);
                    assert!(bindings.len() < before, "{path} {pin}");
                    let rejection = reprint(providers, program, &mut unbound, row, &trial).unwrap_err();
                    assert!(rejection.message.contains("local Linux writer binding"));
                    assert!(!unbound.tables["functions"].contains_key(pin));
                }
                match reprint(providers, program, &mut package, row, &trial) {
                    Ok(key) => {
                        assert_eq!(&key, pin, "{path} pass {pass}");
                        let fresh = &package.tables["functions"][pin];
                        assert_eq!(package.function_signature(fresh).unwrap().typed, signature.typed);
                        // Includes all local spellings, reference sidecars, target
                        // scope, semantic AST and both independently restored hashes.
                        assert_eq!(fresh, row, "{path} {pin} pass {pass}");
                        if pass == 0 && crate::frame_validator::ordinary_covers(fresh) {
                            crate::frame_validator::ordinary_output::check_controls(&program.name, &package, fresh)
                                .unwrap_or_else(|e| panic!("{path} {pin}: {e}"));
                            checked_validator = true;
                        }
                        trial = fresh["named_text"]["text"].as_str().unwrap().to_owned();
                    }
                    Err(error) => {
                        failures.push(format!("{path} {pin} pass {pass}: {}", error.message));
                        continue 'catalog;
                    }
                }
            }
        }
        assert!(&package.tables["functions"] == functions, "{path}: changed function table");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(checked_validator, "missing named compiler validator in the selected corpus");
}

fn identifiers(tokens: TokenStream, names: &mut Vec<String>) {
    for token in tokens {
        match token {
            TokenTree::Group(g) => identifiers(g.stream(), names),
            // An expression tail may be printed with an explicit return.
            TokenTree::Ident(i) if i == "return" => {}
            TokenTree::Ident(i) => names.push(i.to_string()),
            _ => {}
        }
    }
}

// Select both public names at the current package version. Each pair must
// denote one typed implication. No body or native context is supplied.
#[test]
#[ignore = "requires Z3 and the current Linux libm package"]
fn selected_sqrt_refinements() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/libm");
    let program = crate::Server::load_snapshot(&path).unwrap().0;
    let version = crate::Server::unified_version_hash(&program).unwrap();
    let package = program.package();
    let mut solver = crate::z3_solver::Solver::spawn().unwrap();
    let mut pairs = BTreeSet::new();
    for (ty, names) in [
        ("F32", ["libm.sqrt_f32", "libm.sqrtf"]),
        ("F64", ["libm.sqrt_f64", "libm.sqrt"]),
        ("F80", ["libm.sqrt_f80", "libm.sqrtl"]),
    ] {
        let [primary, alias] = names.map(|name| {
            let mut matches = package.tables["bindings"].values().filter(|binding| {
                let interface = binding["interface_hash"].as_str().unwrap();
                binding["version_hash"] == version && package.tables["interfaces"][interface]["name"] == name
            });
            let binding = matches.next().unwrap_or_else(|| panic!("missing {name} at {version}"));
            assert!(matches.next().is_none(), "ambiguous {name} at {version}");
            let interface = &package.tables["interfaces"][binding["interface_hash"].as_str().unwrap()];
            let pin = binding["impl_hash"].as_str().unwrap();
            let row = &package.tables["functions"][pin];
            assert_eq!(interface["function_signature_hash"].as_str().unwrap(),
                       row["function_signature_hash"].as_str().unwrap());
            let public = interface["public_contract_hash"].as_str().unwrap();
            let provided = row["provided_contract_hash"].as_str().unwrap();
            assert_ne!(public, provided, "identical contracts for {name}");
            (pin, public, provided)
        });
        assert_eq!(primary, alias, "inconsistent {names:?} at {version}");
        let (pin, public, provided) = primary;
        assert!(pairs.insert((public, provided)), "duplicate contract pair for {ty}");
        let row = &package.tables["functions"][pin];
        let signature = crate::float_verification::signature(&package, row).unwrap();
        assert_eq!(signature["parameters"].as_array().unwrap().len(), 1);
        assert_eq!(signature["parameters"][0]["type"], ty);
        assert_eq!(signature["result"], ty);
        let check = json!({"kind":"public_refinement", "contract_hash":public});
        let job = crate::float_verification::job(&package, pin, signature, &check, None).unwrap();
        assert_eq!(job["provided_contract_hash"], provided);
        for field in ["required_rules", "provided_rules"] {
            assert!(job[field].as_array().unwrap().iter().any(|r| r["kind"] == "ensures"));
        }
        let output = crate::floating_native::run(
            &json!({"floating_jobs":[job]}), Some(&mut solver), &Default::default(),
        ).unwrap();
        assert_eq!(output["floating_checks"].as_array().unwrap().len(), 1);
        let result = &output["floating_checks"][0];
        assert_eq!(result["kind"], "public_refinement");
        assert_eq!(result["implementation_hash"], pin);
        assert_eq!(result["contract_hash"], public);
        assert_eq!(result["provided_contract_hash"], provided);
        assert_eq!(result["status"], "VERIFIED", "{output}");
        println!("public refinement {version} {ty} {pin} {provided} -> {public} {}", output["floating_solver"]);
    }
}

#[test]
fn typed_float_locals_preserve_linux_libm_rows_after_cold_restore() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/libm");
    let (program, _) = crate::Server::load_snapshot(&path).unwrap();
    let mut package = program.package();
    // Exercise ordered bit operations, a pinned call followed by a branch,
    // and nested calls whose argument and contract order must not change.
    let cases = [
        ("cdd4b31581edd5a1992ac3b5fc41ee4b8fc9f768d68a8a1e9f0937aa91e2d4ca",
         "203ca38d8d50dbd0349317b331896a64110d3c671ce75e03eba2fd044729f7ca",
         "exponent", "U64"),
        ("5df1bf27d7d1643b08bcd6c7b6c7d39c5914ce0e0f679b4a25b75ab73699fc51",
         "1413f8bda262e3b8fb71af1a1018336296945e791319feaf3707836f62d68ab9",
         "integral", "F32"),
        ("58fba6057c8ca532e9b073c55dfc08079efe75a98709a12987af5835034aa4ee",
         "cd4bd7083d1698751635f4a97c6ad1afaa1502f99fb158bc40a5d5eaefcb0893",
         "widened", "F64"),
    ];
    for (pin, variant, local, ty) in cases {
        let mut expected = package.tables.get_mut("functions").unwrap().remove(pin).unwrap();
        let source = expected["named_text"]["text"].as_str().unwrap();
        let typed = |ty: &str| source.replacen(
            &format!("let {local} ="), &format!("let {local}: {ty} ="), 1,
        );
        let printed = typed(ty);
        assert_ne!(source, printed);
        assert!(reprint(None, &program, &mut package, &expected, &typed("Bool")).is_err());
        let tokens = printed.parse::<TokenStream>().unwrap().to_string();
        assert_eq!(reprint(None, &program, &mut package, &expected, &tokens).unwrap(), variant);
        // ADR-074 binds the spelling even when the typed projection is unchanged.
        expected["named_text"]["text"] = json!(printed);
        expected["impl_hash"] = json!(variant);
        assert_ne!(pin, variant);
        assert_eq!(package.tables["functions"][variant], expected);
        assert!(package.tables.get_mut("functions").unwrap()
            .insert(pin.to_owned(), program.tables["functions"][pin].clone()).is_none());
    }
    cold_reprint_libm(&program, &package, cases.map(|(pin, variant, _, _)| (pin, variant)));
}

#[test]
fn shuffle_bindings_preserve_linux_libm_rows_after_cold_restore() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/libm");
    let (program, _) = crate::Server::load_snapshot(&path).unwrap();
    let mut package = program.package();
    let pins = [
        ("92831d51a911f9696344c9ca26309097ab666667933ee51c191949aa75bcede8",
         "3af1bdb88f592d0be54244cc775c78dd276abf8a107b18383624c352df5e10f6"),
        ("e713f2c045975bd474c3e0e092acada2223b6473f38302557ef4a399953c2b50",
         "b244c6bd384e757bec13417c29594604c894f6c0e6bf2cb4adc435ef521026b3"),
    ];
    for (pin, variant) in pins {
        let mut expected = package.tables.get_mut("functions").unwrap().remove(pin).unwrap();
        let source = expected["named_text"]["text"].as_str().unwrap();
        assert_eq!(reprint(None, &program, &mut package, &expected, source).unwrap(), pin);
        assert_eq!(package.tables.get_mut("functions").unwrap().remove(pin).unwrap(), expected);

        let named = source.replace("lanes", "cells").replace("left", "cells").replace("right", "cells2");
        let reject = |bad: String| {
            assert_ne!(bad, named);
            let sig = package.function_signature(&expected).unwrap();
            assert!(llmlang_spg::named_function_text::NamedFunctionText::from_simd(&sig, &bad).is_err(),
                "unexpected shuffle admission: {bad}");
        };
        for (from, to) in [
            ("cells", "control"), ("cells", "vector_from_array"),
            ("let cells", "let mut cells"), ("cells[", "missing["),
            ("control >> 2u8", "control >> 4u8"), ("control >> 6u8", "control << 6u8"),
            ("control & 3u8", "control & 2u8"), ("control & 3u8", "control & 3u16"),
            ("as USize", "as U8"), ("vector_from_array([", "vector_from_array([0,"),
        ] {
            reject(named.replacen(from, to, 1));
        }
        if named.contains("cells2") {
            reject(named.replace("cells2", "cells"));
            reject(named.replacen("cells2[", "cells[", 1));
            reject(named.replace("vector_to_array(b)", "vector_to_array(a)"));
        }
        let grouped = named.replace("3u8", "0x03u8").replace("control >>", "(control) >>");
        assert_eq!(reprint(None, &program, &mut package, &expected, &grouped).unwrap(), variant);
        expected["named_text"]["text"] = json!(named);
        expected["impl_hash"] = json!(variant);
        assert_ne!(pin, variant);
        assert_eq!(package.tables["functions"][variant], expected);
        assert!(package.tables.get_mut("functions").unwrap()
            .insert(pin.to_owned(), program.tables["functions"][pin].clone()).is_none());
    }
    cold_reprint_libm(&program, &package, pins);
}

fn cold_reprint_libm<const N: usize>(original: &crate::Program, package: &Package, pins: [(&str, &str); N]) {
    let temp = tempfile::tempdir().unwrap();
    let saved = temp.path().join("libm");
    llmlang_spg::save(&saved, package, Default::default()).unwrap();
    // Keep the publication and all original rows. Only the unselected functions
    // are new, so derive the complete feature index for this temporary catalog.
    let mut expanded = original.clone();
    expanded.tables = package.tables.clone();
    crate::publication_storage::write_package_metadata(&saved, &expanded).unwrap();
    let (cold, _) = crate::Server::load_snapshot(&saved).unwrap();
    let mut restored = cold.package();
    assert_eq!(restored.tables, package.tables);
    assert_eq!(crate::Server::unified_version_hash(&cold).unwrap(),
               crate::Server::unified_version_hash(original).unwrap());
    for pin in pins.into_iter().flat_map(|(old, new)| [old, new]) {
        let row = restored.tables.get_mut("functions").unwrap().remove(pin).unwrap();
        let text = row["named_text"]["text"].as_str().unwrap();
        assert_eq!(reprint(None, &cold, &mut restored, &row, text).unwrap(), pin);
        assert_eq!(restored.tables["functions"][pin], row);
    }
}

// Re-author the portable selection in isolation, without the stdlib's
// platform bindings, layouts, dependencies or verification history.
fn portable_sources(package: &Package, selected: &Exports) -> Vec<Value> {
    let mut operations = Vec::new();
    let mut contracts = BTreeMap::new();
    for ((name, _, _), (api, pin)) in selected {
        let id = name.strip_prefix("stdlib.").unwrap();
        let row = &package.tables["functions"][pin];
        let provided = row["provided_contract_hash"].as_str().unwrap();
        assert_eq!(package.tables["interfaces"][api]["public_contract_hash"], provided);
        let contract = contracts.entry(provided).or_insert_with(|| {
            let local = format!("{id}_contract");
            let rules: Vec<_> = package.tables["contract_rules"].values()
                .filter(|rule| rule["contract_hash"] == provided)
                .map(|rule| {
                    let mut fields = rule.as_object().unwrap().clone();
                    fields.remove("contract_hash");
                    fields.remove("rule_hash");
                    fields
                }).collect();
            operations.push(json!({"op":"put_contract", "id":local, "rules":rules}));
            local
        });
        let signature = &package.tables["function_signatures"]
            [row["function_signature_hash"].as_str().unwrap()]["function_signature_content"];
        let source = row["named_text"]["text"].as_str().unwrap();
        // Preserve the spelling controls, including the significant inner
        // group in 0 - (value + 1). The original pins must be recovered.
        let mut body = source.to_owned();
        let optional: &[&str] = match id {
            "is_ascii_digit" => &["value >= 48u8", "value <= 57u8"],
            "unsigned_abs" => &["value >= 0", "0 - (value + 1)", "one_less + 1u64"],
            _ => &[],
        };
        for expression in optional {
            let grouped = format!("({expression})");
            assert!(body.contains(&grouped), "{name}");
            body = body.replace(&grouped, expression);
        }
        let tokens = body.parse::<TokenStream>().unwrap().to_string();
        let alternate = tokens.replace(" :: ", "::").replace(" (", "(").replace(" ;", ";");
        assert_eq!(alternate.parse::<TokenStream>().unwrap().to_string(), tokens, "{name}");
        let interface = format!("{id}_api");
        operations.extend([
            json!({"op":"put_function", "id":id, "signature":signature,
                   "canonical_body":format!("\n{alternate}\n"), "provided_contract":{"local":contract}}),
            json!({"op":"put_interface", "id":interface, "name":name, "signature":signature,
                   "public_contract":{"local":contract}}),
            json!({"op":"bind", "interface":{"local":interface}, "implementation":{"local":id},
                   "expected_implementation":null}),
        ]);
    }
    operations
}

#[test]
fn darwin_portable_named_print() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib");
            let published = crate::Server::load_snapshot(&path).unwrap().0.package();
            let mut expected = exports(&published).unwrap();
            expected.retain(|(_, arch, os), _| arch.is_empty() && os.is_empty());
            let operations = portable_sources(&published, &expected);
            let state = crate::tests::private_state_directory();
            let mut server = crate::Server::open_with_store(state.path(), crate::StateStore::Memory).unwrap();
            let workspace = server.call("create_package", json!({
                "name": "stdlib",
                "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
                "unified": true,
            })).unwrap();
            let empty = workspace["workspace_id"].as_str().unwrap();
            let mut seed = server.workspace(empty).unwrap().program.clone();
            // Replay-only observations need an existing function. Preserve
            // just its declaration and contract, without bindings or proofs.
            for (_, pin) in expected.values() {
                let row = &published.tables["functions"][pin];
                if !crate::unified_source::is_empty_sequence(row) {
                    continue;
                }
                for (table, key) in [
                    ("function_signatures", row["function_signature_hash"].as_str().unwrap()),
                    ("contracts", row["provided_contract_hash"].as_str().unwrap()),
                    ("functions", pin.as_str()),
                ] {
                    seed.tables.get_mut(table).unwrap()
                        .insert(key.to_owned(), published.tables[table][key].clone());
                }
            }
            if !seed.tables["functions"].is_empty() {
                assert!(server.call("apply_change_set", json!({
                    "workspace_id": empty, "expected_revision": 0,
                    "idempotency_key": "no-archive", "operations": operations,
                })).is_err());
                assert!(server.workspace(empty).unwrap().program.tables["functions"].is_empty());
            }
            let restored = server.start_workspace(server.state.clone(), "", seed).unwrap();
            let id = restored["workspace_id"].as_str().unwrap();
            server.call("apply_change_set", json!({
                "workspace_id": id,
                "expected_revision": 0,
                "idempotency_key": "portable",
                "operations": operations,
            })).unwrap();
            let program = &server.workspace(id).unwrap().program;
            crate::publication::check_draft_selection(&server, program).unwrap();
            let mut package = program.package();
            let selected = exports(&package).unwrap();
            assert_eq!(selected, expected);
            assert_eq!(selected.len(), 21);
            assert_eq!(program.tables["functions"].len(), 21);
            assert!(program.tables["verification_runs"].is_empty());
            let mut replayed = BTreeSet::new();
            for ((name, arch, os), (api, pin)) in selected {
                assert!(arch.is_empty() && os.is_empty(), "{name}");
                assert!(replayed.insert(pin.clone()), "{name}");
                let row = &program.tables["functions"][&pin];
                assert_eq!(row["provided_contract_hash"], program.tables["interfaces"][&api]["public_contract_hash"], "{name}");
                let text = row["named_text"]["text"].as_str().unwrap();
                assert_eq!(package.tables.get_mut("functions").unwrap().remove(&pin).as_ref(), Some(row));
                assert_eq!(reprint(Some(&server), program, &mut package, row, text).unwrap(), pin, "{name}");
                assert_eq!(&package.tables["functions"][&pin], row, "{name}");
            }
        }).unwrap().join().unwrap();
}
