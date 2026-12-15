//! U149 inventory and identity rehearsal over the checked-in publications.
//! Mechanical source identities and admitted unified versions are separate
//! outputs. The former cannot be imported or used as verification evidence.
use super::*;
use proc_macro2::{TokenStream, TokenTree};
use std::{ops::Range, path::Path, sync::LazyLock};

struct Publication {
    path: PathBuf,
    snapshot: String,
    program: Program,
}

fn load_publications(root: &Path) -> Result<BTreeMap<String, Publication>> {
    let mut publications = BTreeMap::new();
    for family in ["packages", "examples"] {
        for directory in fs::read_dir(root.join(family))? {
            let path = directory?.path();
            if !path.join("package.json").is_file() {
                continue;
            }
            let (program, snapshot) = Server::load_snapshot(&path)?;
            if program.unified || program.selection.binding_version.is_none() {
                return Err(validation("expected a versioned historical input"));
            }
            if publications
                .insert(
                    program.name.clone(),
                    Publication {
                        path,
                        snapshot,
                        program,
                    },
                )
                .is_some()
            {
                return Err(validation("ambiguous publication name"));
            }
        }
    }
    Ok(publications)
}

fn dependency_order(publications: &BTreeMap<String, Publication>) -> Result<Vec<&str>> {
    let mut remaining: BTreeSet<_> = publications.keys().map(String::as_str).collect();
    let mut order = Vec::new();
    while !remaining.is_empty() {
        let mut next = None;
        for name in &remaining {
            let dependencies = &publications[*name].program.manifest.dependencies;
            for (provider, label) in dependencies {
                if publications
                    .get(provider)
                    .and_then(|p| p.program.selection.binding_version.as_ref())
                    != Some(label)
                {
                    return Err(validation(format!(
                        "{name}: missing exact dependency {provider}@{label}"
                    )));
                }
            }
            if dependencies
                .keys()
                .all(|provider| !remaining.contains(provider.as_str()))
            {
                next = Some(*name);
                break;
            }
        }
        let name = next.ok_or_else(|| validation("cycle in publication dependencies"))?;
        remaining.remove(name);
        order.push(name);
    }
    Ok(order)
}

fn renamed_type(text: &str) -> Result<String> {
    static SIZE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\b(?:Isize|ISize|Usize)\b").unwrap());
    let mut replacement = Vec::new();
    for token in SIZE.find_iter(text) {
        if token.as_str() != "Usize" {
            return Err(validation(
                "signed size type requires a separate type decision",
            ));
        }
        replacement.push((token.range(), "USize".to_owned()));
    }
    Ok(apply_edits(text, replacement))
}

fn apply_edits(text: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut output = text.to_owned();
    let mut limit = text.len();
    for (range, value) in edits {
        assert!(range.end <= limit, "edits overlap");
        limit = range.start;
        output.replace_range(range, &value);
    }
    output
}

/// The source is tokenized before editing. Spans retain exact whitespace and
/// leave comments, wire spellings and literals alone. Literal occurrences
/// in the self-hosted compiler are reported separately for grammar review.
fn size_tokens(
    input: TokenStream,
    edits: &mut Vec<(Range<usize>, String)>,
    literals: &mut Vec<Range<usize>>,
) -> Result<()> {
    for token in input {
        match token {
            TokenTree::Group(group) => size_tokens(group.stream(), edits, literals)?,
            TokenTree::Ident(ident) if ident == "Usize" => {
                edits.push((ident.span().byte_range(), "USize".into()));
            }
            TokenTree::Ident(ident) if ident == "Isize" || ident == "ISize" => {
                return Err(validation(
                    "signed size type requires a separate type decision",
                ));
            }
            TokenTree::Literal(literal) if literal.to_string().contains("Usize") => {
                literals.push(literal.span().byte_range());
            }
            _ => {}
        }
    }
    Ok(())
}

fn spelling_edits(source: &str) -> Result<(Vec<(Range<usize>, String)>, usize)> {
    let stream: TokenStream = source.parse().map_err(validation)?;
    let mut edits = Vec::new();
    let mut literals = Vec::new();
    size_tokens(stream, &mut edits, &mut literals)?;
    if !edits.is_empty() {
        use syn::visit_mut::{self, VisitMut};

        #[derive(Default)]
        struct TypeSpans(BTreeSet<usize>);

        impl VisitMut for TypeSpans {
            fn visit_type_path_mut(&mut self, node: &mut syn::TypePath) {
                if node.qself.is_none() && node.path.is_ident("Usize") {
                    self.0
                        .insert(node.path.segments[0].ident.span().byte_range().start);
                }
                visit_mut::visit_type_path_mut(self, node);
            }

            fn visit_expr_path_mut(&mut self, node: &mut syn::ExprPath) {
                if node.qself.is_none()
                    && node.path.leading_colon.is_none()
                    && node.path.segments.len() > 1
                    && node.path.segments[0].ident == "Usize"
                {
                    self.0
                        .insert(node.path.segments[0].ident.span().byte_range().start);
                }
                visit_mut::visit_expr_path_mut(self, node);
            }
        }

        let mut body: syn::Block = syn::parse_str(source).map_err(validation)?;
        let mut types = TypeSpans::default();
        types.visit_block_mut(&mut body);
        for (range, _) in &edits {
            if source.get(range.clone()) != Some("Usize") || !types.0.contains(&range.start) {
                return Err(validation(
                    "Usize token is outside a recognized type position",
                ));
            }
        }
    }
    Ok((edits, literals.len()))
}

/// Apply the same type-token edit used by the closure map to a leaf witness.
pub(super) fn restamp_source(source: &str) -> Result<String> {
    let (edits, literals) = spelling_edits(source)?;
    if literals != 0 {
        return Err(validation(
            "size spelling in a source literal requires review",
        ));
    }
    Ok(apply_edits(source, edits))
}

fn signatures(package: &Package, staged: &mut Package) -> Result<BTreeMap<String, String>> {
    let mut mapping = BTreeMap::new();
    for (old, row) in &package.tables["function_signatures"] {
        let text = row["function_signature_content"].as_str().unwrap();
        let signature = llmlang_spg::resolve_function_signature(&package.manifest, old, text)
            .map_err(validation)?;
        // Render from typed content so argument identifiers are never renamed.
        let mut typed = signature.typed;
        rename_signature_types(&mut typed)?;
        let new = staged
            .stage_function_signature(&typed)
            .map_err(validation)?;
        if old != &new {
            mapping.insert(old.clone(), new);
        }
    }
    Ok(mapping)
}

fn rename_signature_types(node: &mut Value) -> Result<()> {
    match node {
        Value::String(text) => *text = renamed_type(text)?,
        Value::Object(fields) => {
            for (key, value) in fields {
                if !matches!(key.as_str(), "name" | "type_parameters") {
                    rename_signature_types(value)?;
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                rename_signature_types(value)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn mechanics(
    server: &Server,
    program: &Program,
    previous: &BTreeMap<String, String>,
) -> Result<(Value, BTreeMap<String, String>, bool)> {
    let package = program.package();
    let mut staged = package.clone();
    let signature_map = signatures(&package, &mut staged)?;
    let mut pending = BTreeMap::new();
    let mut sources = BTreeMap::new();
    for (old, row) in &package.tables["functions"] {
        if let Some(source) = row["canonical_body"].as_str() {
            let (edits, literals) = spelling_edits(source)?;
            if !edits.is_empty() || literals != 0 {
                sources.insert(
                    old,
                    json!({"type_tokens": edits.len(), "literals_for_review": literals}),
                );
            }
            let pins = if source.contains("call") && !native::is_syscall_wrapper(&program.name, row)
            {
                upgrade::exact_call_pins(source)?
            } else {
                Vec::new()
            };
            pending.insert(old, (edits, pins));
        }
    }
    let directly_affected = !signature_map.is_empty() || !sources.is_empty();
    let mut implementations = BTreeMap::new();
    let mut unsupported = BTreeMap::new();
    let catalog = server.native_catalogs(program)?;
    let combined = server.combined_package(program)?;
    while !pending.is_empty() {
        let next = pending
            .iter()
            .find(|(_, (_, pins))| pins.iter().all(|(_, pin)| !pending.contains_key(pin)))
            .map(|(id, _)| *id)
            .ok_or_else(|| validation("cycle among direct calls"))?;
        let (mut edits, pins) = pending.remove(next).unwrap();
        let row = &package.tables["functions"][next];
        if let Some(pin) = pins
            .iter()
            .map(|(_, pin)| pin)
            .find(|pin| unsupported.contains_key(*pin))
        {
            unsupported.insert(next.clone(), format!("unresolved candidate callee {pin}"));
            continue;
        }
        for (span, pin) in pins {
            if let Some(new) = implementations.get(&pin).or_else(|| previous.get(&pin)) {
                edits.push((span, format!("\"{new}\"")));
            }
        }
        let old_signature = row["function_signature_hash"].as_str().unwrap();
        let signature_changed = signature_map.get(old_signature);
        if edits.is_empty() && signature_changed.is_none() {
            continue;
        }
        let contract = row["provided_contract_hash"].as_str().unwrap();
        let target = llmlang_spg::target_scope(row).map_err(validation)?;
        let original = package.function_signature(row).map_err(validation)?;
        let new_source = json!(apply_edits(row["canonical_body"].as_str().unwrap(), edits));
        let mut candidate = row.clone();
        if let Some(signature) = signature_changed {
            candidate["function_signature_hash"] = json!(signature);
        }
        let new_signature = staged.function_signature(&candidate).map_err(validation)?;
        let next_id = if changes::function_identity(
            &original.typed,
            &row["canonical_body"],
            contract,
            target,
        )? == *next
        {
            changes::function_identity(&new_signature.typed, &new_source, contract, target)
        } else {
            let bindings = &catalog.interfaces[next];
            let historical =
                native::implementation_identity(&program.name, &combined, row, bindings);
            let mut native_inputs = combined.clone();
            native_inputs
                .tables
                .get_mut("function_signatures")
                .unwrap()
                .extend(staged.tables["function_signatures"].clone());
            if historical.as_ref().is_ok_and(|id| id == next) {
                // The old body supplies the unchanged qualified call names
                // and old binding pins for this historical-formula witness.
                native::implementation_identity_for_body(
                    &program.name,
                    &native_inputs,
                    &candidate,
                    bindings,
                    &new_source,
                )
            } else {
                Err(validation(
                    "historical implementation preimage uses an unsupported formula",
                ))
            }
        };
        match next_id {
            Ok(id) => {
                assert_ne!(*next, id);
                implementations.insert(next.clone(), id);
            }
            Err(error) => {
                unsupported.insert(next.clone(), error.message);
            }
        }
    }
    for (old, row) in &package.tables["functions"] {
        if !row["canonical_body"].is_string()
            && row["function_signature_hash"]
                .as_str()
                .is_some_and(|key| signature_map.contains_key(key))
        {
            unsupported.insert(
                old.clone(),
                "changed foreign or non-source prototype requires admission".into(),
            );
        }
    }
    let mut blocked_bindings = BTreeSet::new();
    for row in staged.tables.get_mut("bindings").unwrap().values_mut() {
        let old = row["impl_hash"].as_str().unwrap();
        if unsupported.contains_key(old) {
            blocked_bindings.insert(row["version_hash"].as_str().unwrap().to_owned());
        }
        if let Some(new) = implementations.get(old) {
            row["impl_hash"] = json!(new);
        }
    }
    let mut bindings = BTreeMap::new();
    for (version, row) in &package.tables["versions"] {
        if !blocked_bindings.contains(version) {
            let calculated = changes::binding_identity(&staged, version)?;
            if row["binding_hash"] != calculated {
                bindings.insert(row["binding_hash"].as_str().unwrap(), calculated);
            }
        }
    }
    let mut interfaces = BTreeMap::<&str, BTreeMap<&str, Value>>::new();
    for binding in package.tables["bindings"].values() {
        let previous = binding["interface_hash"].as_str().unwrap();
        let old_impl = binding["impl_hash"].as_str().unwrap();
        let interface = &package.tables["interfaces"][previous];
        let old_signature = package.tables["functions"][old_impl]["function_signature_hash"]
            .as_str()
            .unwrap();
        if let Some(signature) = signature_map.get(old_signature) {
            let name = interface["name"].as_str().unwrap();
            let contract = interface["public_contract_hash"].as_str().unwrap();
            let prototype =
                llmlang_spg::semantic_identity::interface_hash(name, contract, signature)
                    .map_err(validation)?;
            interfaces.entry(previous).or_default().insert(old_signature, json!({
                "name": name, "candidate_interface_hash": prototype, "function_signature_hash": signature,
            }));
        }
    }
    Ok((
        json!({
            "signature_hashes": signature_map, "source_bodies": sources,
            "candidate_interfaces": interfaces,
            "source_implementation_hashes": implementations, "local_binding_hashes": bindings,
            "blocked_implementations": unsupported, "blocked_bindings": blocked_bindings,
        }),
        implementations,
        directly_affected,
    ))
}

fn digest_inputs(path: &Path) -> Result<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            let digest = format!("{:x}", Sha256::digest(fs::read(entry.path())?));
            files.insert(entry.file_name().to_string_lossy().into_owned(), digest);
        }
    }
    Ok(files)
}

fn admit(baseline: &Path, source: &BTreeMap<String, Publication>, name: &str) -> Result<Value> {
    let attempt = tests::private_state_directory();
    fs::copy(
        baseline.join("state.json"),
        attempt.path().join("state.json"),
    )?;
    upgrade::copy_package_entry(&baseline.join("packages"), &attempt.path().join("packages"))?;
    let publication = &source[name];
    let scope = [(
        name.to_owned(),
        publication
            .program
            .selection
            .binding_version
            .clone()
            .unwrap(),
    )];
    let result = match Server::migrate_unified_copy(attempt.path(), None, Some(&scope)) {
        Ok(report) => {
            let inputs = &report["publications"][&publication.snapshot];
            let archive = attempt.path().join("packages").join(name).join("@unified");
            let (program, _) = Server::load_snapshot(&archive)?;
            assert_eq!(
                Server::unified_version_hash(&program)?,
                inputs["version_hash"]
            );
            assert_eq!(program.publication_inputs()?["imports"], inputs["imports"]);
            assert!(program.tables["function_signatures"].values().all(|row| {
                row["function_signature_content"]
                    .as_str()
                    .is_some_and(|text| !text.contains("Usize"))
            }));
            let store = tests::private_state_directory();
            let mut restored = Server::open(store.path())?;
            let imported = restored.call("import_package", json!({"path":archive}))?;
            assert_eq!(imported["version_hash"], inputs["version_hash"]);
            assert_eq!(imported["imports"], inputs["imports"]);
            let mapping: Value = read_object(&attempt.path().join(migration::MAPPING_FILE))?;
            let record = mapping["packages"]
                .as_array()
                .unwrap()
                .iter()
                .find(|record| record["old_snapshot_id"] == publication.snapshot)
                .unwrap();
            if name == BUILTIN && cfg!(all(target_os = "linux", target_arch = "x86_64")) {
                let built = restored.call("build_package", json!({
                    "package_name":name, "target":"linux-x86_64",
                    "expected_version_hash":inputs["version_hash"], "expected_imports":inputs["imports"],
                }))?;
                assert_eq!(
                    built["build_inputs"]["version_hash"],
                    inputs["version_hash"]
                );
                let old = restored.call("build_package", json!({
                    "package_name":name, "target":"linux-x86_64",
                    "expected_version_hash":"4b12494b9878ad77abb56989314b1537063173777c535650a682b319d376eeb9",
                    "expected_imports":inputs["imports"],
                })).unwrap_err();
                assert_eq!(old.code, "MissingDependency");
            }
            json!({
                "status":"published_and_restored", "publication_inputs":inputs,
                "row_keys":record["row_keys"], "functions":record["functions"],
                "interfaces":record["interfaces"], "bindings":record["bindings"],
            })
        }
        Err(error) => {
            assert!(!attempt.path().join("state.pb").exists());
            assert!(
                fs::read(attempt.path().join("state.json"))?
                    == fs::read(baseline.join("state.json"))?
            );
            json!({"status":"refused", "code":error.code, "message":error.message})
        }
    };
    let archive = Path::new("packages").join(name).join(&scope[0].1);
    assert_eq!(
        digest_inputs(&baseline.join(&archive))?,
        digest_inputs(&attempt.path().join(archive))?
    );
    Ok(result)
}

fn generate(root: &Path) -> Result<Value> {
    let publications = load_publications(root)?;
    let order = dependency_order(&publications)?;
    let baseline = tests::private_state_directory();
    let mut server = Server::open_with_store(baseline.path(), StateStore::File)?;
    for name in &order {
        let publication = &publications[*name];
        let receipt = server.import(&publication.path)?;
        assert_eq!(receipt["snapshot_id"], publication.snapshot);
        let target = server.package_path(&publication.program)?;
        if !target.is_dir() {
            fs::create_dir_all(target.parent().unwrap())?;
            upgrade::copy_package_entry(&publication.path, &target)?;
        }
    }
    server.storage.save_state(&server.state)?;
    let mut mapping = BTreeMap::new();
    let mut recalculated = BTreeMap::new();
    for name in &order {
        let publication = &publications[*name];
        let program = &publication.program;
        let (identities, rewrites, direct) = mechanics(&server, program, &recalculated)
            .map_err(|error| validation(format!("{}: {error}", publication.path.display())))?;
        recalculated.extend(rewrites);
        let pins = program
            .manifest
            .dependencies
            .iter()
            .map(|(provider, label)| {
                let selected = &publications[provider];
                (
                    provider,
                    json!({"label":label, "snapshot":selected.snapshot}),
                )
            })
            .collect::<BTreeMap<_, _>>();
        let dependent = pins
            .keys()
            .any(|provider| mapping.contains_key(provider.as_str()));
        if direct || dependent {
            mapping.insert(*name, json!({
                "path": publication.path.strip_prefix(root).unwrap(), "historical_snapshot":publication.snapshot,
                "historical_dependencies":pins, "observed_old_spelling":direct,
                "mechanical":identities,
            }));
        }
    }
    drop(server);
    let selected: Vec<_> = order
        .into_iter()
        .filter(|name| mapping.contains_key(name))
        .collect();
    for name in &selected {
        mapping.get_mut(name).unwrap()["unified_admission"] =
            admit(baseline.path(), &publications, name)?;
    }
    let comparison = syscall_projection::evaluate(&publications["syscalls"].program.package())?;
    let report = &comparison.report;
    assert_eq!(
        report["provider_version"],
        mapping[BUILTIN]["unified_admission"]["publication_inputs"]["version_hash"]
    );
    Ok(json!({
        "kind":"llmlang-size-spelling-rehearsal/v1","order":selected,"publications":mapping,
        "unapproved_syscall_comparison": {
            "canonical_identities":report["canonical_identities"],
            "contract_rule_keys":comparison.rule_keys,
            "candidate_catalog_digest":report["candidate_catalog_digest"],
            "candidate_version_hash":report["candidate_version_hash"],
        },
    }))
}

#[test]
#[ignore = "rehearse the checked-in publication closure in isolated stores"]
fn usize_publication_rehearsal() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let report = generate(&root)?;
    let publications = report["publications"].as_object().unwrap();
    assert_eq!(publications.len(), 18);
    assert_eq!(
        publications
            .values()
            .filter(|p| p["observed_old_spelling"] == true)
            .count(),
        12
    );
    assert_eq!(
        publications
            .values()
            .map(|p| p["mechanical"]["signature_hashes"]
                .as_object()
                .unwrap()
                .len())
            .sum::<usize>(),
        73
    );
    assert_eq!(
        publications
            .values()
            .map(|p| p["mechanical"]["source_bodies"].as_object().unwrap().len())
            .sum::<usize>(),
        92
    );
    assert_eq!(
        publications[BUILTIN]["unified_admission"]["status"],
        "published_and_restored"
    );
    assert_eq!(
        publications[BUILTIN]["unified_admission"]["row_keys"]["restamped"]["function_signatures"]
            .as_object()
            .unwrap()
            .len(),
        4,
    );
    let functions = publications[BUILTIN]["unified_admission"]["functions"]
        .as_array()
        .unwrap();
    assert!(functions.iter().any(|row| {
        row["new_body_hash"] == "c529afadfe2b2a3ef29b3ddc6d942192c74f802d9c3394d9ef701a800b235abd"
            && row["new_impl_hash"]
                == "7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037"
    }));
    if let Some(path) = std::env::var_os("LLMLANG_USIZE_MIGRATION_REPORT") {
        write_atomic(Path::new(&path), &report)?;
    }
    Ok(())
}

#[test]
fn bootstrap_size_literal_inventory_matches_published_sources() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let (compiler, snapshot) =
        Server::load_snapshot(&root.join("draft/packages/bootstrap_rust_compiller"))?;
    let expected: Value = read_json(&root.join("review/2026-12-15-u149-bootstrap-literals.json"))?;
    let mut rows = BTreeMap::new();
    for (id, row) in &compiler.tables["functions"] {
        let source = row["canonical_body"]
            .as_str()
            .ok_or_else(|| validation("bootstrap body must be source"))?;
        let mut spans = Vec::new();
        size_tokens(
            source.parse().map_err(validation)?,
            &mut Vec::new(),
            &mut spans,
        )?;
        if spans.is_empty() {
            continue;
        }
        let tokens = spans
            .into_iter()
            .map(|span| {
                let text = &source[span.clone()];
                let role = if text == r#"b"Usize""# {
                    "input_grammar"
                } else if text.starts_with(r#"b"(input: ByteSlice, start: Usize"#) {
                    "signature_check"
                } else if text.starts_with(r#"b"{"#) || text.starts_with(r#"b"\n{"#) {
                    "exact_llmlang_source_template"
                } else {
                    return Err(validation(format!(
                        "unclassified size spelling in {id} at {}",
                        span.start
                    )));
                };
                Ok(json!({
                    "offset": span.start, "length": span.len(), "role": role,
                    "sha256": format!("{:x}", Sha256::digest(text.as_bytes())),
                }))
            })
            .collect::<Result<Vec<_>>>()?;
        rows.insert(id, tokens);
    }
    assert_eq!(
        json!({"compiler_snapshot":snapshot, "literals":rows}),
        expected
    );
    Ok(())
}
