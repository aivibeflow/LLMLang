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
        "../../reports/implementation-073-075-integration-wave9.json"
    )).unwrap();
    let mut failures = Vec::new();
    let mut implementations = BTreeSet::new();
    assert_eq!(inventory["unified"].as_object().unwrap().len(), 37);
    let (mut rows, mut foreign) = (0, 0);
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
            let tokens = source.parse::<TokenStream>().unwrap().to_string();
            let mut trial = format!("/* calculator_ops write_all total_scalar try_arithmetic */\r\n{tokens}\t");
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
    assert_eq!((rows, foreign, implementations.len()), (534, 10, 350));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
