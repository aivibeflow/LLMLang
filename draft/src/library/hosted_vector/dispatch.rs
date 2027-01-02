//! Re-select local direct calls from a stored typed body. A candidate has
//! no source implementation identity, publication or proof of its own.
use super::*;

struct Graph<'a> {
    origin: &'a Publication<'a>,
    target: &'a Publication<'a>,
    active: BTreeSet<String>,
    mapped: BTreeMap<String, String>,
}

impl Graph<'_> {
    fn provider(&mut self, call: &ast::DirectCall) -> Result<String> {
        call.validate()?;
        let key = &call.impl_hash;
        let mut matches = self
            .origin
            .manifest
            .bindings
            .iter()
            .filter(|b| b.impl_hash == *key);
        let binding = matches
            .next()
            .ok_or_else(|| invalid("missing original provider"))?;
        if matches.next().is_some() {
            return Err(invalid("ambiguous original provider"));
        }
        let old = self
            .origin
            .resolve_binding(&binding.interface_hash, false)?;
        if old.impl_hash != *key || old.provided_contract_hash != call.required_contract_hash {
            return Err(invalid("wrong original pin or required contract"));
        }
        if let Some(found) = self.mapped.get(key) {
            return Ok(found.clone());
        }
        let new = self.target.select(&binding.interface_hash)?;
        self.target.check_local(&new.impl_hash, false)?;
        if (new.arch.as_str(), new.os.as_str()) != self.target.member.unwrap().pair()
            || new.function_signature_hash != old.function_signature_hash
            || new.provided_contract_hash != old.provided_contract_hash
        {
            return Err(invalid("provider scope or interface changed"));
        }
        let selected: AstEnvelope = serde_json::from_value(new.canonical_body.clone())?;
        selected.validate()?;
        let body = self.body(old)?;
        if body != new.canonical_body {
            return Err(invalid("selected provider changed typed body"));
        }
        self.mapped.insert(key.clone(), new.impl_hash.clone());
        Ok(new.impl_hash)
    }

    fn body(&mut self, f: SemanticFunction) -> Result<Value> {
        if self.active.len() >= 64 || !self.active.insert(f.impl_hash.clone()) {
            return Err(invalid("recursive or deep dispatch"));
        }
        let mut value = f.canonical_body;
        let original: AstEnvelope = serde_json::from_value(value.clone())?;
        original.validate()?;
        self.visit(&mut value)?;
        self.active.remove(&f.impl_hash);
        Ok(value)
    }

    // Only rewrite typed direct references. Byte literals, including
    // embedded implementation identities and renderer links, are data.
    fn visit(&mut self, v: &mut Value) -> Result<()> {
        match v {
            Value::Object(map) => {
                if map.get("kind").and_then(Value::as_str) == Some("direct_call") {
                    let pin: ast::DirectCall = serde_json::from_value(map["reference"].clone())?;
                    map["reference"]["impl_hash"] = Value::String(self.provider(&pin)?);
                }
                for child in map.values_mut() {
                    self.visit(child)?;
                }
            }
            Value::Array(items) => {
                for child in items {
                    self.visit(child)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// Render an unpublished candidate against exact source providers. The
/// original publication supplies syntax only, never execution authority.
pub fn lower_dispatch_candidate(
    member: SourceTarget,
    original: (&Package, &str),
    interface: &str,
    selected: (&Package, &str),
    vector_package: &Package,
    builtin: &Package,
) -> Result<Witness> {
    if !matches!(member, SourceTarget::C | SourceTarget::Rust) {
        return Err(invalid("unsupported member"));
    }
    let origin = Publication::new(original.0, original.1)?;
    let target = Publication::for_target(selected.0, selected.1, Some(member))?;
    let vectors = target.vector_dependency(vector_package)?;
    let builtin = vectors.primitive_dependency(builtin)?;
    let providers = Providers { vectors, builtin };
    let mut graph = Graph {
        origin: &origin,
        target: &target,
        active: BTreeSet::new(),
        mapped: BTreeMap::new(),
    };
    let root = origin.select(interface)?;
    let syntax = json!({"version":original.1,"interface":interface,"implementation":root.impl_hash,
        "body":root.body_hash,"contract":root.provided_contract_hash,"signature":root.function_signature_hash});
    // Check the full selected call sites independently after checking
    // original and selected callee bodies. Never issue a canonical identity
    // or reuse the original proof for this unpublished projection.
    let envelope: AstEnvelope = serde_json::from_value(graph.body(root)?)?;
    envelope.validate_source_borrows(member.pair().1)?;
    let body = envelope.body;
    if body.callable_kind != ast::ScalarCallableKind::Synchronous
        || body.callable_form != ast::ScalarCallableForm::Ordinary
        || body.result != owner_type()
        || graph.mapped.is_empty()
    {
        return Err(invalid("expected synchronous vector dispatch"));
    }
    let (source, helpers) =
        control::lower(&target, &providers, &body.parameters, &body.statements)?;
    if helpers.len() != graph.mapped.len()
        || graph.mapped.values().any(|k| !helpers.contains_key(k))
    {
        return Err(invalid("incomplete dispatch provider coverage"));
    }
    Ok(Witness {
        source,
        selection: json!({"syntax":syntax,"member":member.pair(),"bindings":graph.mapped,
        "providers":target.provenance()?,(VECTOR_PROVIDER_KEY):providers.vectors.provenance()?,(PRIMITIVE_KEY):providers.builtin.provenance()?,
        "helpers":helpers,"execution":"Unsupported","published":false}),
    })
}

/// Derive the mode-four candidate from the stored caller, the ordinary
/// frame input and two selected local source providers. The new rewrite is
/// deliberately not considered equivalent to the stored implementation.
/// Its replacement table still needs independent translator correspondence.
pub fn lower_frame_arm_candidate(
    member: SourceTarget,
    original: (&Package, &str),
    interfaces: (&str, &str),
    selected: (&Package, &str),
    vector_package: &Package,
    builtin: &Package,
    input_io: &Package,
) -> Result<Witness> {
    source_arm(
        member,
        original,
        interfaces,
        selected,
        vector_package,
        builtin,
        Input::Frame(input_io),
    )
}

/// Mode three consumes a reserved renderer *record*. The append provider
/// and its builtin import come from the input graph, separate from the
/// standard library supplying the source member's byte-vector operations.
pub fn lower_reserved_arm_candidate(
    member: SourceTarget,
    original: (&Package, &str),
    interfaces: (&str, &str),
    selected: (&Package, &str),
    source_libraries: (&Package, &Package),
    input_libraries: (&Package, &Package),
) -> Result<Witness> {
    source_arm(
        member,
        original,
        interfaces,
        selected,
        source_libraries.0,
        source_libraries.1,
        Input::Reserved(input_libraries),
    )
}

enum Input<'a> {
    Frame(&'a Package),
    Reserved((&'a Package, &'a Package)),
    Validator(&'a Package, &'a str),
}

/// Derive a mode-two projection using the separate source proof package
/// for the serialized validator. The emitter publication supplies the
/// scanner and reader. Neither publication grants the projector a proof.
pub fn lower_validator_arm_candidate(
    member: SourceTarget,
    original: (&Package, &str),
    interfaces: (&str, &str),
    selected: (&Package, &str),
    source_libraries: (&Package, &Package),
    validator: (&Package, &str),
) -> Result<Witness> {
    source_arm(
        member,
        original,
        interfaces,
        selected,
        source_libraries.0,
        source_libraries.1,
        Input::Validator(validator.0, validator.1),
    )
}

fn source_arm(
    member: SourceTarget,
    original: (&Package, &str),
    interfaces: (&str, &str),
    selected: (&Package, &str),
    vector_package: &Package,
    builtin: &Package,
    kind: Input<'_>,
) -> Result<Witness> {
    let target = Publication::for_target(selected.0, selected.1, Some(member))?;
    let vectors = target.vector_dependency(vector_package)?;
    let builtin = vectors.primitive_dependency(builtin)?;
    let providers = Providers { vectors, builtin };
    let SelectedArm {
        arm,
        expected,
        mut selection,
        ..
    } = select_arm(member, original, interfaces, &target, kind)?;
    let (source, helpers) = control::lower(
        &target,
        &providers,
        &arm.body.parameters,
        &arm.body.statements,
    )?;
    if helpers.keys().ne(expected.iter()) {
        return Err(invalid("incomplete frame arm"));
    }
    selection["helpers"] = json!(helpers);
    selection[VECTOR_PROVIDER_KEY] = providers.vectors.provenance()?;
    selection[PRIMITIVE_KEY] = providers.builtin.provenance()?;
    Ok(Witness { source, selection })
}

struct SelectedArm {
    entry: SemanticFunction,
    links: String,
    arm: AstEnvelope,
    expected: BTreeSet<String>,
    selection: Value,
}

// Resolve the input and its helper bindings before any backend renders it.
// A combined projection always calls this on the same member publication.
fn select_arm(
    member: SourceTarget,
    original: (&Package, &str),
    interfaces: (&str, &str),
    target: &Publication,
    kind: Input<'_>,
) -> Result<SelectedArm> {
    use crate::canonical_ast::{ordinary_run_frame as frame, row_projector};
    use crate::named_function_text::NamedFunctionText;
    use crate::unified_imports::{from_rows, selected_package_version};
    if !matches!(member, SourceTarget::C | SourceTarget::Rust) {
        return Err(invalid("unsupported frame member"));
    }
    let origin = Publication::new(original.0, original.1)?;
    let root = origin.select(interfaces.0)?;
    let named = root
        .named_text
        .as_ref()
        .ok_or_else(|| invalid("missing dispatcher source"))?;
    let calls = named
        .row_projector_calls()?
        .ok_or_else(|| invalid("expected row dispatch"))?;
    let links = named
        .row_guards()?
        .ok_or_else(|| invalid("missing renderer links"))?;
    let [copy, append] = named.package_references.as_slice() else {
        return Err(invalid("expected vector operations"));
    };
    let envelope: AstEnvelope = serde_json::from_value(root.canonical_body.clone())?;
    envelope.validate()?;
    if row_projector::project(&calls, copy, append, &links)? != envelope.body {
        return Err(invalid("dispatcher projection changed"));
    }
    let input = origin.select(interfaces.1)?;
    let mut reserved = None;
    let mut validator = None;
    let (entry, mode, signature, provider, inputs, link_bytes) = match kind {
        Input::Validator(package, version) => {
            // Check the ordinary source terms and all five ordered calls,
            // including the layout's nested providers, then require that the
            // selected member root reproduces the very same typed body.
            let checked = check_validator_member(
                member,
                original.0,
                original.1,
                interfaces.1,
                package,
                version,
            )?;
            let target = Publication::for_target(package, version, Some(member))?;
            let root = target.select(interfaces.1)?;
            target.check_local(&root.impl_hash, false)?;
            let typed: AstEnvelope = serde_json::from_value(root.canonical_body.clone())?;
            let reference = crate::named_function_text::validator_member::reference(
                &typed.body,
                member.pair().1,
            )?;
            if root.function_signature_hash != input.function_signature_hash
                || root.provided_contract_hash != input.provided_contract_hash
                || serde_json::to_value(reference)? != input.canonical_body
            {
                return Err(invalid(
                    "member validator differs from selected ordinary input",
                ));
            }
            let lowered = lower_validator_member(member, package, version, interfaces.1)?;
            if checked["witness"]["source"] != lowered.source {
                return Err(invalid("member validator lowering changed"));
            }
            let mut bytes = String::new();
            let mut seen = BTreeSet::new();
            let ordinary: AstEnvelope = serde_json::from_value(input.canonical_body.clone())?;
            let vir = ast::verification_ir::frame_validator::project_language(
                &ordinary,
                &original
                    .0
                    .function_signature(&original.0.tables["functions"][&input.impl_hash])?,
            )?;
            // Links identify the literal calls in the serialized input. First
            // occurrence wins only for identical implementation/contract pairs.
            for (call, _) in vir.calls() {
                if seen.insert((call.impl_hash.clone(), call.required_contract_hash.clone())) {
                    bytes.push_str(&call.impl_hash);
                    bytes.push_str(&call.required_contract_hash);
                }
            }
            if seen.len() != 4 {
                return Err(invalid("incomplete validator links"));
            }
            validator = Some(json!({"root":root.impl_hash,"member_body":root.body_hash,
            "links":bytes,"subject":checked["subject"],"query_digest":checked["query_digest"],
            "proof_digest":checked["proof_digest"]}));
            (
                input,
                2,
                ast::frame_validator::SIGNATURE,
                version.to_string(),
                Value::Null,
                bytes,
            )
        }
        Input::Reserved((lib, core)) => {
            let entry =
                NamedFunctionText::reopen_reserved_renderer(&origin.package.manifest, &input)?;
            let lib = origin.dependency(&copy.package_slot, lib)?;
            let core = lib.primitive_dependency(core)?;
            let provider = lib.manifest.version_hash()?;
            let base = core.manifest.version_hash()?;
            let link = format!("{base}{provider}");
            if links.renderer_links != link.as_bytes() {
                return Err(invalid("renderer link tuple disagrees with imports"));
            }
            let named = entry
                .named_text
                .as_ref()
                .ok_or_else(|| invalid("missing renderer text"))?;
            let [_, _, requirement] = named.package_references.as_slice() else {
                return Err(invalid("missing bounded append"));
            };
            let bounded = lib.resolve(requirement)?;
            if (bounded.arch.as_str(), bounded.os.as_str()) != HOST {
                return Err(invalid("wrong bounded append scope"));
            }
            let schedule = super::result_owner::schedule(&entry, requirement)?;
            reserved = Some(
                json!({"append":bounded.impl_hash,"append_body":bounded.body_hash,
            "requirement":requirement,(PRIMITIVE_KEY):base,"schedule":schedule,"links":link}),
            );
            (
                entry,
                3,
                ast::byte_renderer_source::reserved::SIGNATURE,
                provider,
                Value::Null,
                link,
            )
        }
        Input::Frame(input_io) => {
            let entry = NamedFunctionText::reopen_ordinary_run_frame(
                &input.impl_hash,
                &origin.package.tables["functions"][&input.impl_hash],
            )?;
            let frame = frame::Frame::from_body(&entry.canonical_body)?;
            let selected = origin.dependency(&frame.io[0].package_slot, input_io)?;
            for call in &frame.io {
                let function = selected.resolve(call)?;
                frame.check_provider(input_io, call, &input_io.tables["functions"][&function.impl_hash])?;
            }
            let provider = selected.manifest.version_hash()?;
            let inputs = crate::unified_imports::provider_inputs_from_rows(&provider, &input_io.tables["imports"])?;
            (
                entry,
                4,
                frame::SIGNATURE,
                provider.to_string(),
                json!(inputs),
                provider.to_string(),
            )
        }
    };
    let imports = from_rows(&origin.package.tables["imports"], true)?;
    crate::unified_imports::resolve_import(
        &origin.manifest.imports,
        &copy.package_slot,
        crate::unified_imports::ImportType::NativePackage,
    )?;
    if (mode != 2 && selected_package_version(&imports, &copy.package_slot)? != provider)
        || (entry.arch.as_str(), entry.os.as_str()) != HOST
        || entry.function_signature_hash
            != crate::signature::digest(&origin.package.manifest, signature)
        || entry.provided_contract_hash != ast::empty_length_contract()
    {
        return Err(invalid("wrong selected frame input"));
    }
    let mut graph = Graph {
        origin: &origin,
        target,
        active: BTreeSet::new(),
        mapped: BTreeMap::new(),
    };
    let mut reader = calls[0].clone();
    reader.impl_hash = graph.provider(&reader)?;
    let prior = &calls[match mode {
        2 => 3,
        3 => 2,
        _ => 1,
    }];
    let mut candidates = origin
        .manifest
        .bindings
        .iter()
        .filter(|b| b.impl_hash == prior.impl_hash);
    let api = &candidates
        .next()
        .ok_or_else(|| invalid("missing rewrite binding"))?
        .interface_hash;
    let old = origin.select(api)?;
    let rewrite = target.select(api)?;
    target.check_local(&rewrite.impl_hash, false)?;
    let text = rewrite
        .named_text
        .as_ref()
        .ok_or_else(|| invalid("missing named rewrite"))?;
    let mut expected = BTreeSet::from([reader.impl_hash.clone(), rewrite.impl_hash.clone()]);
    if mode == 2 {
        check_source_loop(target, Some(text), &rewrite.provided_contract_hash)?;
        let (_, pins) = text
            .link_validator()?
            .ok_or_else(|| invalid("missing validator scanner"))?;
        for pin in pins {
            expected.insert(pin.impl_hash);
        }
        if expected.len() != 4 {
            return Err(invalid("aliased validator helper"));
        }
    } else {
        let windows = text
            .checked_source_windows()?
            .ok_or_else(|| invalid("missing replacement windows"))?;
        if windows.preserve_quotes != (mode == 3)
            || windows.input
                != entry
                    .named_text
                    .as_ref()
                    .ok_or_else(|| invalid("missing frame text"))?
                    .text
                    .as_bytes()
        {
            return Err(invalid("rewrite does not guard the selected frame"));
        }
    }
    if candidates.next().is_some()
        || old.impl_hash != prior.impl_hash
        || rewrite.impl_hash == prior.impl_hash
        || (rewrite.arch.as_str(), rewrite.os.as_str()) != member.pair()
        || rewrite.provided_contract_hash != prior.required_contract_hash
        || rewrite.function_signature_hash != old.function_signature_hash
    {
        return Err(invalid("rewrite does not guard the selected frame"));
    }
    let arm = row_projector::source_arm(
        reader.clone(),
        ast::DirectCall {
            impl_hash: rewrite.impl_hash.clone(),
            required_contract_hash: prior.required_contract_hash.clone(),
        },
        copy,
        &entry,
        mode,
        link_bytes.as_bytes(),
    )?;
    arm.validate_source_borrows(member.pair().1)?;
    let mut selection = json!({
            "member":member.pair(),"published":false,"execution":"Unsupported","projection":arm,
            "original":root.impl_hash,"original_rewrite":old.impl_hash,"publication":original.1,
            "entry":entry.impl_hash,"signature":entry.function_signature_hash,"contract":entry.provided_contract_hash,
            "provider":provider,"provider_inputs":inputs,"reader":reader.impl_hash,"rewrite":rewrite.impl_hash,
            "selected":target.provenance()?
    });
    if let Some(info) = validator {
        selection["validator"] = info;
    }
    if let Some(info) = reserved {
        selection["reserved"] = info;
    }
    Ok(SelectedArm {
        entry, links: link_bytes,
        arm,
        expected,
        selection,
    })
}

mod current;
pub use current::{prepare_current_dispatch, select_current_dispatch, SelectedDispatch};
pub(crate) use current::ResolvedDispatcher;
