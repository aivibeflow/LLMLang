//! Test the actual framing regions before owner dispatch. Only the two
//! observed views at the boundary are copied by the test continuation.
//! No partial body is published or supplied to the verifier.
use super::*;
use std::path::Path;

fn load(path: &Path) -> Package {
    crate::load(path, &[crate::CALLABLE_EFFECTS_LANGUAGE_VERSION], Default::default()).unwrap()
}

fn selected(caller: &Publication, name: &str) -> SemanticFunction {
    let (api, _) = caller.package.tables["interfaces"].iter()
        .find(|(_, row)| row["name"] == format!("bootstrap_rust_compiller.{name}")).unwrap();
    caller.select(api).unwrap()
}

fn render(
    caller: &Publication, providers: &Providers, parameters: &[BodyType], region: &[S],
    observe: [u32; 2], reader: &SemanticFunction,
) -> Result<String> {
    let mut unit = Unit {
        selected_calls: BTreeMap::new(),
        caller, providers: Some(providers), definitions: String::new(), rust: String::new(),
        helpers: BTreeMap::new(), active: BTreeSet::new(), compiled: BTreeMap::new(),
    };
    let (frame, params) = Frame::prefix(&mut unit, parameters, region)?;
    assert_eq!(unit.helpers.len(), 1);
    assert_eq!(unit.helpers[&reader.impl_hash]["body"], reader.body_hash);
    let [a, b] = observe.map(|id| E::Binding { id });
    let steps = [Step::Owner(100, Init::Copy(&a)), Step::Append(100, &b),
                 Step::Exit(Init::Take(100), vec![])];
    if caller.member == Some(SourceTarget::Rust) {
        let mut src = include_str!("../../../server/bootstrap_vector_runtime.rs").to_string();
        src.push_str(&unit.rust);
        rust_control::function(&mut src, "pub fn run", parameters, &frame, region, Some(&steps))?;
        Ok(src)
    } else {
        Ok(format!("{}\nenum {{ ARITHMETIC_OVERFLOW = 1, INVALID_RANGE = 2 }};\n{}\n\
            int checked_run(llmlang_buffer *out{params}) {{\n{}{}{}\n}}\n",
            c11::PRELUDE, unit.definitions, frame.declarations, frame.code, c11::checked_steps(&steps)))
    }
}

// Rebuild the canonical projection using its own builder and an independently
// selected, same-body reader. Keep the original executable and its pins intact.
fn exercise(
    original: &Publication, caller: &Publication, providers: &Providers, output: &Path, name: &str,
) {
    let stored = selected(original, name);
    let old = selected(original, "field_end");
    let reader = selected(caller, "field_end");
    assert_ne!(old.impl_hash, reader.impl_hash);
    assert_eq!(old.body_hash, reader.body_hash);
    assert_eq!(old.function_signature_hash, reader.function_signature_hash);
    assert_eq!(old.provided_contract_hash, reader.provided_contract_hash);
    let named = stored.named_text.unwrap();
    let [copy, append] = named.package_references.as_slice() else { panic!() };
    let envelope: AstEnvelope = serde_json::from_value(stored.canonical_body).unwrap();
    envelope.validate().unwrap();
    let project = |pin: &str| {
        if let Some(mut calls) = named.row_projector_calls().unwrap() {
            assert_eq!(calls[0].impl_hash, old.impl_hash);
            calls[0].impl_hash = pin.into();
            let links = named.row_guards().unwrap().unwrap();
            (ast::row_projector::project(&calls, copy, append, &links).unwrap(), 11, [14, 15])
        } else {
            let mut calls = named.call_projector_calls().unwrap().unwrap();
            assert_eq!(calls[0].impl_hash, old.impl_hash);
            calls[0].impl_hash = pin.into();
            (ast::call_projector::project(&calls, copy, append).unwrap(), 10, [9, 10])
        }
    };
    assert_eq!(project(&old.impl_hash).0, envelope.body);
    let (body, stop, observe) = project(&reader.impl_hash);
    let prefix = &body.statements[..stop];
    let other = match caller.member.unwrap() {
        SourceTarget::C => SourceTarget::Rust,
        SourceTarget::Rust => SourceTarget::C,
        SourceTarget::JavaScript => unreachable!(),
    };
    let other_pin = caller.manifest.bindings.iter().find(|b|
        b.os == other.pair().1 && b.arch.is_empty()
        && caller.package.tables["interfaces"][&b.interface_hash]["name"]
            == "bootstrap_rust_compiller.field_end"
    ).unwrap();
    eprintln!("{name} original={} member={} reader={}", stored.impl_hash,
              caller.member.unwrap().pair().1, reader.impl_hash);
    let emit = |s: &[S]| render(caller, providers, &body.parameters, s, observe, &reader);
    assert!(emit(&envelope.body.statements[..stop]).is_err(), "portable pin accepted");
    assert!(emit(&project(&other_pin.impl_hash).0.statements[..stop]).is_err());
    assert!(emit(&body.statements).is_err(), "unsupported dispatch accepted");
    let member = caller.member.unwrap().pair().1;
    let save = |label: &str, s: &[S]| {
        let text = emit(s).unwrap();
        std::fs::write(output.join(format!("{name}-{member}-{label}")), text).unwrap();
    };
    save("checked", prefix);
    let mut bad = prefix.to_vec();
    let S::Let { initializer: E::ArrayLiteral { elements, length }, .. } = &mut bad[1] else { panic!() };
    let end = E::Integer { ty: ScalarType::Usize, value: length.to_string() };
    elements.pop();
    assert!(emit(&bad).is_err());
    let mut bad = prefix.to_vec();
    let S::While { body: loop_body, .. } = &mut bad[5] else { panic!() };
    let S::Let { initializer: E::DirectCall { reference, .. }, .. } = &mut loop_body[0] else { panic!() };
    reference.required_contract_hash = "0".repeat(64);
    assert!(emit(&bad).is_err());
    for label in ["shared", "write", "read", "escape", "overflow"] {
        let mut bad = prefix.to_vec();
        let S::While { body: loop_body, .. } = &mut bad[5] else { panic!() };
        let stmt = loop_body.iter_mut().find(|s| matches!(s, S::Assign { place: Place::Element { .. }, .. })).unwrap();
        let S::Assign { place: Place::Element { base, index }, .. } = stmt else { panic!() };
        match label {
            "shared" => **base = E::Binding { id: 0 },
            "write" => **index = end.clone(),
            "read" => **index = E::Index { base: base.clone(), index: Box::new(end.clone()) },
            "escape" => **index = E::SliceLen { operand: base.clone() },
            _ => **index = E::CheckedArithmetic {
                operator: CheckedArithmetic::Add,
                left: Box::new(E::Integer { ty: ScalarType::Usize, value: u64::MAX.to_string() }),
                right: Box::new(end.clone()),
            },
        }
        if matches!(label, "shared" | "escape") {
            assert!(emit(&bad).is_err());
        } else {
            // Internal renderer fault controls only. These are not packages.
            save(label, &bad);
        }
    }
}

#[test]
#[ignore = "run through source_offset_regions_e2e.py with live MCP publications"]
fn selected_offset_regions() {
    with_publications(|original, caller, providers, output| {
        for name in ["row_projector", "project_call"] {
            exercise(original, caller, providers, output, name);
        }
    });
}

fn with_publications(run: impl Fn(&Publication, &Publication, &Providers, &Path)) {
    let output = std::env::current_dir().unwrap();
    let packages = output.join("packages");
    let maintained = load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/bootstrap_rust_compiller"));
    let version = maintained.tables["versions"].keys().next().unwrap();
    let original = Publication::new(&maintained, version).unwrap();
    let root = load(&packages.join("bootstrap_rust_compiller/@unified"));
    let stdlib = load(&packages.join("stdlib/@unified"));
    let builtin = load(&packages.join("builtin/@unified"));
    for member in [SourceTarget::C, SourceTarget::Rust] {
        let caller = Publication::for_target(&root, &std::env::var("TEST_VERSION").unwrap(), Some(member)).unwrap();
        let vectors = caller.dependency("stdlib", &stdlib).unwrap();
        let builtin = vectors.dependency("builtin", &builtin).unwrap();
        let providers = Providers { vectors, builtin };
        run(&original, &caller, &providers, &output);
    }
}

// Follow the maintained mode-one path up to the real owned tail return.
// The driver fixes v4 to 1. No unselected branch is published or compiled
// as though it had verified source providers.
#[test]
#[ignore = "run through source_owner_return_e2e.py with live MCP publications"]
fn selected_owner_returns() {
    with_publications(|original, caller, providers, output| {
        let stored = selected(original, "row_projector");
        let named = stored.named_text.unwrap();
        let [copy, append] = named.package_references.as_slice() else { panic!() };
        let links = named.row_guards().unwrap().unwrap();
        let mut calls = named.row_projector_calls().unwrap().unwrap();
        let envelope: AstEnvelope = serde_json::from_value(stored.canonical_body).unwrap();
        envelope.validate().unwrap();
        let project = |calls: &[ast::DirectCall; 8]| ast::row_projector::project(calls, copy, append, &links).unwrap();
        assert_eq!(project(&calls), envelope.body);
        let join = selected(caller, "emit_join");
        let field = selected(caller, "field_end");
        for (slot, name, provider) in [(0, "field_end", &field), (4, "emit_join", &join)] {
            let old = selected(original, name);
            assert_eq!(calls[slot].impl_hash, old.impl_hash);
            assert_eq!(old.provided_contract_hash, provider.provided_contract_hash);
            assert_eq!(old.function_signature_hash, provider.function_signature_hash);
            if slot == 0 {
                assert_eq!(old.body_hash, provider.body_hash);
            } else {
                let original_text = old.named_text.unwrap();
                let (_, [scan, quote]) = original_text.link_join().unwrap().unwrap();
                let exact = original_text.text
                    .replace(&scan.impl_hash, &selected(caller, "scan").impl_hash)
                    .replace(&quote.impl_hash, &selected(caller, "quoted_pin").impl_hash);
                assert_eq!(exact, provider.named_text.as_ref().unwrap().text);
            }
            calls[slot].impl_hash = provider.impl_hash.clone();
        }
        let body = project(&calls);
        let emit = |s: &[S]| lower(caller, providers, &body.parameters, s);
        assert!(emit(&body.statements).is_err(), "unqualified full dispatch");
        let mut path = body.statements[..11].to_vec();
        for (i, mode) in [4, 3, 2, 1].into_iter().enumerate() {
            let S::If { condition: E::Compare { operator: Comparison::Equal, left, right },
                        then_branch, else_branch } = &body.statements[11 + i] else { panic!() };
            assert_eq!(**left, E::Binding { id: 4 });
            assert_eq!(**right, E::Integer { ty: ScalarType::U8, value: mode.to_string() });
            assert!(else_branch.is_empty());
            if mode == 1 { path.extend_from_slice(then_branch); }
        }
        let (source, helpers) = emit(&path).unwrap();
        assert_eq!(helpers.len(), 4);
        for provider in [&field, &join, &selected(caller, "scan"), &selected(caller, "quoted_pin")] {
            let h = &helpers[&provider.impl_hash];
            assert_eq!(h["body"], provider.body_hash);
            assert_eq!(h["contract"], provider.provided_contract_hash);
            assert_eq!(h["signature"], provider.function_signature_hash);
            assert_eq!(h["scope"], json!(caller.member.unwrap().pair()));
        }
        let api = helpers[&join.impl_hash]["interface"].as_str().unwrap();
        assert_eq!(caller.binding(api).unwrap().impl_hash, join.impl_hash);
        let member = caller.member.unwrap().pair().1;
        eprintln!("{member} row={} mode=1 helpers={}", stored.impl_hash, json!(helpers));
        std::fs::write(output.join(format!("{member}-return")), source).unwrap();

        let other = caller.manifest.bindings.iter().find(|b|
            b.interface_hash == api && b.os != member && b.arch.is_empty()).unwrap();
        for label in ["scope", "native", "signature", "contract", "missing", "arity", "range"] {
            let mut bad = path.clone();
            let Some(S::Return { value: E::DirectCall { reference, signature, arguments } }) =
                bad.last_mut() else { panic!() };
            match label {
                "scope" => reference.impl_hash = other.impl_hash.clone(),
                "native" => reference.impl_hash = selected(original, "emit_join").impl_hash,
                "signature" => *signature =
                    DirectCallSignature::borrowed(vec![view_type(), view_type()],
                                                  BodyType::Scalar(ScalarType::Bool)).unwrap(),
                "contract" => reference.required_contract_hash = "0".repeat(64),
                "missing" => reference.impl_hash = "0".repeat(64),
                "arity" => { arguments.pop(); }
                _ => {
                    // Failure before transfer must leave the result slot empty.
                    arguments[1] = E::RangeSlice {
                        base: Box::new(E::Binding { id: 5 }),
                        start: Box::new(E::Integer { ty: ScalarType::Usize, value: "257".into() }),
                        end: None,
                    };
                    let (text, _) = emit(&bad).unwrap();
                    std::fs::write(output.join(format!("{member}-range")), text).unwrap();
                    continue;
                }
            }
            assert!(emit(&bad).is_err(), "accepted {label}");
        }
        // Check the binding independently of the implementation's presence
        // in the selected closure. Corrupt only an in-memory negative control.
        let mut broken = Publication::for_target(caller.package,
            &std::env::var("TEST_VERSION").unwrap(), caller.member).unwrap();
        broken.manifest.bindings.retain(|b| b.impl_hash != join.impl_hash);
        assert!(lower(&broken, providers, &body.parameters, &path).is_err());
        let binding = caller.binding(api).unwrap().clone();
        broken.manifest.bindings.extend([binding.clone(), binding]);
        assert!(lower(&broken, providers, &body.parameters, &path).is_err());
        eprintln!("{member} refused scope, native, signature, contract, missing, arity, absent and duplicate binding");
        // Tail forwarding is valid only while there are no outstanding owners.
        let owner = body.statements.iter().find(|s|
            matches!(s, S::Let { ty, .. } if *ty == owner_type())).unwrap();
        path.insert(path.len() - 1, owner.clone());
        assert!(emit(&path).is_err(), "bypassed cleanup");
    });
}

// Mode zero and the capacity signature select the final branch. Keep the
// framing checks and the complete guard, writer, append and transfer path.
#[test]
#[ignore = "run through source_capacity_loan_e2e.py with live MCP publications"]
fn selected_capacity_loan() {
    with_publications(|original, caller, providers, output| {
        let stored = selected(original, "row_projector");
        let named = stored.named_text.unwrap();
        let [copy, append] = named.package_references.as_slice() else { panic!() };
        let links = named.row_guards().unwrap().unwrap();
        let mut calls = named.row_projector_calls().unwrap().unwrap();
        let envelope: AstEnvelope = serde_json::from_value(stored.canonical_body).unwrap();
        envelope.validate().unwrap();
        let project = |calls: &[ast::DirectCall; 8]|
            ast::row_projector::project(calls, copy, append, &links).unwrap();
        assert_eq!(project(&calls), envelope.body);
        let scanner = selected(caller, "scan");
        let writer = selected(caller, "operand_guard");
        let reader = selected(caller, "field_end");
        for (slot, name, new) in [(0, "field_end", &reader), (7, "operand_guard", &writer)] {
            let old = selected(original, name);
            assert_eq!(calls[slot].impl_hash, old.impl_hash);
            assert_eq!(old.function_signature_hash, new.function_signature_hash);
            assert_eq!(old.provided_contract_hash, new.provided_contract_hash);
            if slot == 0 {
                assert_eq!(old.body_hash, new.body_hash);
            } else {
                let portable = selected(original, "scan");
                assert_eq!(portable.body_hash, scanner.body_hash);
                assert_eq!(old.named_text.unwrap().text.replace(&portable.impl_hash, &scanner.impl_hash),
                           new.named_text.as_ref().unwrap().text);
            }
            calls[slot].impl_hash = new.impl_hash.clone();
        }
        let body = project(&calls);
        let emit = |s: &[S]| lower(caller, providers, &body.parameters, s);
        assert!(emit(&body.statements).is_err());
        let mut path = body.statements[..11].to_vec();
        for (i, mode) in [4, 3, 2, 1].into_iter().enumerate() {
            let S::If { condition: E::Compare { operator: Comparison::Equal, left, right },
                        else_branch, .. } = &body.statements[11 + i] else { panic!() };
            assert_eq!(**left, E::Binding { id: 4 });
            assert_eq!(**right, E::Integer { ty: ScalarType::U8, value: mode.to_string() });
            assert!(else_branch.is_empty());
        }
        for branch in &body.statements[15..17] {
            let S::If { condition: E::Compare { operator: Comparison::Equal, left, right },
                        else_branch, .. } = branch else { panic!() };
            assert_eq!(**left, E::Binding { id: 14 });
            let E::ByteString { bytes, .. } = right.as_ref() else { panic!() };
            assert_ne!(bytes, b"(length: I32, capacity: I32) -> I32");
            assert!(else_branch.is_empty());
        }
        path.extend_from_slice(&body.statements[17..]);
        let (source, helpers) = emit(&path).unwrap();
        assert_eq!(helpers.len(), 3);
        for provider in [&reader, &writer, &scanner] {
            let h = &helpers[&provider.impl_hash];
            assert_eq!(h["scope"], json!(caller.member.unwrap().pair()));
            assert_eq!(h["signature"], provider.function_signature_hash);
            assert_eq!(h["contract"], provider.provided_contract_hash);
            assert_eq!(h["body"], provider.body_hash);
        }
        let member = caller.member.unwrap().pair().1;
        eprintln!("{member} capacity path row={} helpers={}", stored.impl_hash, json!(helpers));
        std::fs::write(output.join(format!("{member}-capacity")), source).unwrap();
        let other = caller.manifest.bindings.iter().find(|b|
            b.arch.is_empty() && b.os != member && caller.package.tables["interfaces"][&b.interface_hash]["name"]
                == "bootstrap_rust_compiller.operand_guard").unwrap();
        for label in ["alias", "shared", "scope", "contract", "signature", "uninitialized", "bounds"] {
            let mut bad = path.clone();
            let S::If { condition: E::LogicalNot { operand }, .. } = &mut bad[13] else { panic!() };
            let E::DirectCall { reference, signature, arguments } = operand.as_mut() else { panic!() };
            match label {
                "alias" => arguments[0] = arguments[1].clone(),
                "shared" => arguments[1] = arguments[0].clone(),
                "scope" => reference.impl_hash = other.impl_hash.clone(),
                "contract" => reference.required_contract_hash = "0".repeat(64),
                "signature" => {
                    let DirectCallSignature::Borrowed { argument_roles, .. } = signature else { panic!() };
                    argument_roles[1] = ast::ArgumentRole::Shared;
                }
                "uninitialized" => {
                    let S::Let { initializer: E::ArrayLiteral { elements, .. }, .. } = &mut bad[12]
                        else { panic!() };
                    elements.pop();
                }
                _ => {
                    let S::Discard { value: E::PackageCall { arguments, .. } } = &mut bad[15] else { panic!() };
                    let E::ArrayLiteral { elements, .. } = &mut arguments[1] else { panic!() };
                    let E::Index { index, .. } = &mut elements[1] else { panic!() };
                    **index = E::Integer { ty: ScalarType::Usize, value: "4".into() };
                }
            }
            assert!(emit(&bad).is_err(), "accepted {label}");
        }
        let mut broken = Publication::for_target(caller.package,
            &std::env::var("TEST_VERSION").unwrap(), caller.member).unwrap();
        broken.manifest.bindings.retain(|b| b.impl_hash != writer.impl_hash);
        assert!(lower(&broken, providers, &body.parameters, &path).is_err());
        eprintln!("{member} rejected alias, shared destination, scope, contract, signature, initialization, bounds and missing binding");
    });
}

#[test]
#[ignore = "run through source_row_selection_e2e.py with live MCP publications"]
fn selected_dispatch() {
    with_publications(|original, caller, providers, output| {
        let stored = selected(original, "row_projector");
        let api = original.manifest.bindings.iter().find(|b| b.impl_hash == stored.impl_hash).unwrap();
        let member = caller.member.unwrap();
        let witness = lower_dispatch_candidate(member,
            (original.package, original.package.tables["versions"].keys().next().unwrap()),
            &api.interface_hash, (caller.package, &std::env::var("TEST_VERSION").unwrap()),
            providers.vectors.package, providers.builtin.package).unwrap();
        let named = stored.named_text.unwrap();
        let [copy, append] = named.package_references.as_slice() else { panic!() };
        let links = named.row_guards().unwrap().unwrap();
        let mut calls = named.row_projector_calls().unwrap().unwrap();
        let project = |calls: &[ast::DirectCall; 8]| ast::row_projector::project(calls, copy, append, &links).unwrap();
        let envelope: AstEnvelope = serde_json::from_value(stored.canonical_body).unwrap();
        assert_eq!(project(&calls), envelope.body);
        let old = calls.clone();
        for pin in &mut calls {
            pin.impl_hash = witness.selection["bindings"][&pin.impl_hash].as_str().unwrap().into();
        }
        let emit = |calls: &[ast::DirectCall; 8]| {
            let body = project(calls);
            lower(caller, providers, &body.parameters, &body.statements)
        };
        let validate = |calls: &[ast::DirectCall; 8], scope| {
            let mut linked = envelope.clone();
            linked.body = project(calls);
            assert!(linked.validate().is_err());
            linked.validate_source_borrows(scope)
        };
        validate(&calls, member.pair().1).unwrap();
        let foreign = if member == SourceTarget::C { "rust-lang" } else { "c-lang" };
        assert!(validate(&calls, foreign).is_err());
        assert!(validate(&calls, "linux").is_err());
        assert!(envelope.validate_source_borrows(member.pair().1).is_err());
        for i in [0, 7] {
            let mut bad = calls.clone();
            bad[i].impl_hash = old[i].impl_hash.clone();
            assert!(validate(&bad, member.pair().1).is_err());
            bad[i].impl_hash = calls[i].impl_hash.clone();
            bad[i].required_contract_hash = "0".repeat(64);
            assert!(validate(&bad, member.pair().1).is_err());
        }
        let (source, helpers) = emit(&calls).unwrap();
        assert_eq!(source, witness.source);
        assert_eq!(json!(helpers), witness.selection["helpers"]);
        for i in 0..8 {
            let mut stale = calls.clone();
            stale[i] = old[i].clone();
            assert!(emit(&stale).is_err());
            stale[i] = calls[i].clone();
            stale[i].required_contract_hash = "0".repeat(64);
            assert!(emit(&stale).is_err());
        }
        std::fs::write(output.join(format!("dispatch-{}.json", member.pair().1)), serde_json::to_vec(&witness).unwrap()).unwrap();
    });
}

#[test]
#[ignore = "run through source_frame_arm_e2e.py with selected frame input"]
fn selected_current_frame_arm() {
    let io = load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib"));
    with_publications(|original, caller, providers, output| {
        let api = |name: &str| original.package.tables["interfaces"].iter().find(|(_, row)|
            row["name"] == format!("bootstrap_rust_compiller.{name}")).unwrap().0.as_str();
        let member = caller.member.unwrap();
        let render = |frame: &str, version: &str| lower_frame_arm_candidate(member,
            (original.package,original.package.tables["versions"].keys().next().unwrap()),
            (api("row_projector"),frame), (caller.package,version),
            providers.vectors.package,providers.builtin.package, &io);
        let version = std::env::var("TEST_VERSION").unwrap();
        assert!(render(api("run_frame"),&"0".repeat(64)).is_err());
        assert!(render(api("rewrite_launcher"), &version).is_err());
        let witness = render(api("run_frame"), &version).unwrap();
        let typed: AstEnvelope = serde_json::from_value(witness.selection["projection"].clone()).unwrap();
        assert!(typed.validate().is_err());
        let mut wrong = typed.clone();
        let S::Return { value: E::DirectCall { arguments, .. } } = wrong.body.statements.last_mut().unwrap()
            else { panic!() };
        arguments[0] = E::Binding { id: 4 };
        assert!(wrong.validate_source_borrows(member.pair().1).is_err());
        std::fs::write(output.join(format!("frame-{}.json",member.pair().1)),serde_json::to_vec(&witness).unwrap()).unwrap();
    });
}

#[test]
#[ignore = "run through source_reserved_arm_e2e.py with selected reserved renderer"]
fn selected_current_reserved_arm() {
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let lib = load(&packages.join("stdlib"));
    let core = load(&packages.join("builtin"));
    with_publications(|original, caller, providers, output| {
        let api = |name: &str| original.package.tables["interfaces"].iter().find(|(_, row)|
            row["name"] == format!("bootstrap_rust_compiller.{name}")).unwrap().0.as_str();
        let member = caller.member.unwrap();
        let version = std::env::var("TEST_VERSION").unwrap();
        let render = |name: &str, libraries: (&Package,&Package)| lower_reserved_arm_candidate(member,
            (original.package,original.package.tables["versions"].keys().next().unwrap()),
            (api("row_projector"),api(name)), (caller.package,&version),
            (providers.vectors.package,providers.builtin.package), libraries);
        assert!(render("run_frame", (&lib,&core)).is_err());
        assert!(render("render_reserved",(providers.vectors.package,&core)).is_err());
        assert!(render("render_reserved",(&lib,&lib)).is_err());
        let w=render("render_reserved",(&lib,&core)).unwrap();
        let schedule=&w.selection["reserved"]["schedule"];
        assert_eq!(schedule["writes"].as_array().unwrap().len(),97);
        assert_eq!(schedule["release_on_error"].as_array().unwrap().len(),104);
        let typed:AstEnvelope=serde_json::from_value(w.selection["projection"].clone()).unwrap();
        assert!(typed.validate().is_err());
        std::fs::write(output.join(format!("reserved-{}.json", member.pair().1)),serde_json::to_vec(&w).unwrap()).unwrap();
    });
}

#[test]
#[ignore = "run through source_validator_arm_e2e.py with both selected publications"]
fn selected_current_validator_arm() {
    let input = load(Path::new("validator/packages/bootstrap_rust_compiller/@unified"));
    let proof = std::env::var("VALIDATOR_VERSION").unwrap();
    with_publications(|original, caller, providers, output| {
        let api = |name: &str| original.package.tables["interfaces"].iter().find(|(_, row)|
            row["name"] == format!("bootstrap_rust_compiller.{name}")).unwrap().0.as_str();
        let member = caller.member.unwrap();
        let version = std::env::var("TEST_VERSION").unwrap();
        let render = |name: &str, selected_version: &str, input_version: &str| {
            lower_validator_arm_candidate(
                member, (original.package, original.package.tables["versions"].keys().next().unwrap()),
                (api("row_projector"), api(name)), (caller.package, selected_version),
                (providers.vectors.package, providers.builtin.package), (&input, input_version))
        };
        assert!(render("render_reserved", &version, &proof).is_err());
        assert!(render("validator", &proof, &proof).is_err());
        assert!(render("validator", &version, &version).is_err());
        let w = render("validator", &version, &proof).unwrap();
        let mut typed: AstEnvelope = serde_json::from_value(w.selection["projection"].clone()).unwrap();
        assert!(typed.validate().is_err());
        let Some(S::Return { value: E::DirectCall { arguments, .. } }) = typed.body.statements.last_mut()
            else { panic!() };
        assert_eq!(arguments, &[E::Binding { id: 15 }, E::Binding { id: 5 }]);
        arguments[1] = E::Binding { id: 4 };
        assert!(typed.validate_source_borrows(member.pair().1).is_err());
        std::fs::write(output.join(format!("validator-{}.json", member.pair().1)),
                       serde_json::to_vec(&w).unwrap()).unwrap();
    });
}

#[test]
#[ignore = "run through source_current_dispatch_e2e.py with the current combined package"]
fn selected_current_dispatch() {
    let input = load(Path::new("validator/packages/bootstrap_rust_compiller/@unified"));
    let proof = std::env::var("VALIDATOR_VERSION").unwrap();
    let libraries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let vectors = load(&libraries.join("stdlib"));
    let builtin = load(&libraries.join("builtin"));
    with_publications(|original, caller, providers, output| {
        let api = |name: &str| original.package.tables["interfaces"].iter().find(|(_, row)|
            row["name"] == format!("bootstrap_rust_compiller.{name}")).unwrap().0.as_str();
        let member = caller.member.unwrap();
        let version = std::env::var("TEST_VERSION").unwrap();
        let w = prepare_current_dispatch(member,
            (original.package, original.package.tables["versions"].keys().next().unwrap()),
            [api("row_projector"), api("run_frame"), api("render_reserved"), api("validator")],
            (caller.package, &version), (providers.vectors.package, providers.builtin.package),
            (&vectors, &builtin), (&input, &proof)).unwrap();
        let mut typed: AstEnvelope = serde_json::from_value(w.selection["projection"].clone()).unwrap();
        assert!(typed.validate().is_err());
        let other = if member == SourceTarget::C { "rust-lang" } else { "c-lang" };
        assert!(typed.validate_source_borrows(other).is_err());
        let Some(S::If { condition: E::LogicalNot { operand }, .. }) = typed.body.statements.iter_mut()
            .find(|s| matches!(s, S::If { condition: E::LogicalNot { .. }, .. })) else { panic!() };
        let E::DirectCall { arguments, .. } = operand.as_mut() else { panic!() };
        arguments[1] = E::Binding { id: 15 };
        assert!(typed.validate_source_borrows(member.pair().1).is_err());
        std::fs::write(output.join(format!("current-{}.json", member.pair().1)),
                       serde_json::to_vec(&w).unwrap()).unwrap();
    });
}
