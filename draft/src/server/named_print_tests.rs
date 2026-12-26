//! Remove each stored object before both rounds of ordinary named authoring.
use super::*;

#[test]
fn dispatch_ignores_literal_and_comment_contents() {
    let source = r##"{
        /* try_arithmetic */ outer(inner(b"calculator_ops write_all"));
        // syscalls::write
        emit(r#"release total_scalar"#);
    }"##;
    assert_eq!(
        dispatch_identifiers(source).unwrap(),
        BTreeSet::from(["outer".to_owned(), "inner".to_owned(), "emit".to_owned()])
    );
    let locals = dispatch_identifiers(
        "{ let calculator_ops = total_scalar; let write_all = try_arithmetic; }",
    ).unwrap();
    assert_eq!(locals, BTreeSet::from(["let".to_owned()]));
    let calls = dispatch_identifiers(
        "{ calculator_ops::write_all(try_arithmetic(total_scalar({}))) }",
    ).unwrap();
    assert_eq!(calls, BTreeSet::from([
        "calculator_ops".into(), "write_all".into(), "try_arithmetic".into(), "total_scalar".into(),
    ]));
}

fn reprint(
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
        put_unified_function(&program.name, package, &signature, &trial, false, provided, scope)
    }
}

#[test]
fn wave9_named_print() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(corpus)
        .unwrap()
        .join()
        .unwrap();
}

fn corpus() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let inventory: Value = serde_json::from_str(include_str!(
        "../../reports/implementation-073-075-integration-wave11.json"
    )).unwrap();
    let mut failures = Vec::new();
    let mut implementations = BTreeSet::new();
    assert_eq!(inventory["unified"].as_object().unwrap().len(), 39);
    let (mut rows, mut foreign) = (0, 0);
    let mut historical_literals = 0;
    for (path, selection) in inventory["unified"].as_object().unwrap() {
        let (program, _) = crate::Server::load_snapshot(&root.join(path)).unwrap();
        let mut package = program.package();
        let functions = &program.tables["functions"];
        assert_eq!(functions.len() as u64, selection["rows"].as_u64().unwrap());
        for (pin, row) in functions {
            let source = row["named_text"]["text"].as_str().unwrap();
            implementations.insert(pin.clone());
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
            // Wave 11 inventory only. Quoted bootstrap protocol bytes are
            // opaque to the source type checker. Never edit them by spelling.
            if source.contains("Usize") || source.contains("ISize") {
                assert!(path.ends_with("/bootstrap_rust_compiller"), "{path} {pin}");
                let mut names = Vec::new();
                identifiers(stream.clone(), &mut names);
                assert!(!names.iter().any(|n| n == "Usize" || n == "ISize"), "{path} {pin}");
                historical_literals += 1;
            }
            let tokens = stream.to_string();
            let mut trial = format!("/* calculator_ops write_all total_scalar try_arithmetic */\r\n{tokens}\t");
            if source.starts_with("// stdlib ") {
                // The provider receipt selects the graph. TokenStream omits comments.
                let (header, _) = source.split_once('\n').unwrap();
                trial = format!("{header}\n{trial}");
            }
            rows += 1;
            foreign += usize::from(source.starts_with("extern "));
            for pass in 0..2 {
                assert_eq!(trial.parse::<TokenStream>().unwrap().to_string(), tokens);
                let removed = package.tables.get_mut("functions").unwrap().remove(pin);
                assert_eq!(removed.as_ref(), Some(row));
                match reprint(&program, &mut package, row, &trial) {
                    Ok(key) => {
                        assert_eq!(&key, pin, "{path} pass {pass}");
                        let fresh = &package.tables["functions"][pin];
                        assert_eq!(package.function_signature(fresh).unwrap().typed, signature.typed);
                        // Includes all local spellings, reference sidecars, target
                        // scope, semantic AST and both independently restored hashes.
                        assert_eq!(fresh, row, "{path} {pin} pass {pass}");
                        trial = fresh["named_text"]["text"].as_str().unwrap().to_owned();
                    }
                    Err(error) => {
                        failures.push(format!("{path} {pin} pass {pass}: {}", error.message));
                        package.tables.get_mut("functions").unwrap().insert(pin.clone(), row.clone());
                        break;
                    }
                }
            }
        }
    }
    assert_eq!(historical_literals, 16);
    assert_eq!((rows, foreign, implementations.len()), (625, 10, 358));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

// This compares unchanged labeled *source* in the selected unified context.
// It neither migrates the old snapshot nor assigns its old key to a new AST.
#[test]
fn wave9_labeled_print() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(labeled_trials)
        .unwrap()
        .join()
        .unwrap();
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

fn parameter_names(signature: &Value) -> Vec<&str> {
    signature["parameters"].as_array().unwrap().iter()
        .map(|p| p["name"].as_str().unwrap()).collect()
}

fn labeled_trials() {
    use sha2::{Digest, Sha256};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = std::process::Command::new("python3")
        .arg(root.join("build/server/tests/labeled_named_roster.py"))
        .output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let roster: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(roster.as_array().unwrap().len(), 602);
    let mut originals = std::collections::BTreeMap::new();
    let mut selections = std::collections::BTreeMap::<&str, Vec<_>>::new();
    for entry in roster.as_array().unwrap() {
        let path = entry["path"].as_str().unwrap();
        originals.entry(path).or_insert_with(|| {
            crate::Server::load_snapshot(&root.join(path)).unwrap().0.package()
        });
        for target in entry["targets"].as_array().unwrap() {
            selections.entry(target["path"].as_str().unwrap()).or_default().push((entry, target));
        }
    }
    let mut results = Vec::new();
    for (path, trials) in selections {
        let (program, _) = crate::Server::load_snapshot(&root.join(path)).unwrap();
        let original = program.package();
        for (entry, target) in trials {
            let pin = target["impl"].as_str().unwrap();
            let row = &program.tables["functions"][pin];
            let mut package = original.clone();
            let table = package.tables.get_mut("functions").unwrap();
            assert_eq!(table.remove(pin).as_ref(), Some(row));
            let source = entry["source"].as_str().unwrap();
            let labeled = &originals[entry["path"].as_str().unwrap()];
            let old = &labeled.tables["functions"][entry["impl"].as_str().unwrap()];
            assert_eq!(old["canonical_body"], source);
            assert_eq!(row["body_hash"], target["body"]);
            let mut result = json!([entry["impl"], path, pin]);
            let detail = match reprint(&program, &mut package, row, source) {
                Err(error) => json!(["refused", error.message]),
                Ok(key) => {
                    // A successful call that finds another stored object would
                    // not establish a fresh print or preserve the author's names.
                    assert!(key == pin || !original.tables["functions"].contains_key(&key));
                    let fresh = package.tables.get_mut("functions").unwrap().remove(&key).unwrap();
                    let printed = fresh["named_text"]["text"].as_str().unwrap();
                    let old_sig = labeled.function_signature(old).unwrap();
                    let new_sig = package.function_signature(&fresh).unwrap();
                    assert_eq!(parameter_names(&old_sig.typed), parameter_names(&new_sig.typed));
                    let (mut before, mut after) = (Vec::new(), Vec::new());
                    identifiers(source.parse().unwrap(), &mut before);
                    identifiers(printed.parse().unwrap(), &mut after);
                    assert_eq!(before, after, "{path} {pin}");
                    let again = reprint(&program, &mut package, row, printed).unwrap();
                    assert_eq!(again, key);
                    assert_eq!(package.tables["functions"][&again], fresh);
                    let status = if &fresh == row {
                        assert_eq!(key, pin);
                        "exact"
                    } else if key == pin {
                        "different presentation"
                    } else {
                        "different implementation"
                    };
                    json!([status, key, fresh["body_hash"]])
                }
            };
            result.as_array_mut().unwrap().push(detail);
            println!("labeled-trial {result}");
            results.push(result);
        }
    }
    assert_eq!(results.len(), 389);
    // Pin every (old implementation, selected path, current implementation,
    // result including both hashes or the exact refusal) in deterministic order.
    let digest = Sha256::digest(serde_json::to_vec(&results).unwrap());
    assert_eq!(format!("{digest:x}"), "a8cc212cef3775d2e62cc97f318e6957b9f29e48ee8b929f2d1ff03a8f589202");
}
