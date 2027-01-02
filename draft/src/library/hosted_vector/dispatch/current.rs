//! Whole typed projection before storage. No raw body or caller-supplied
//! feature set is accepted here. The only inputs are live publications and
//! the interfaces of the serialized records.
use super::*;
use crate::named_function_text::{CurrentGrammar, NamedFunctionText};
use crate::record::{decode_function_in, encode_function_in};
use crate::semantic_identity::{identity, record_implementation_hash};
use ast::row_projector;

// Only constructed here, once all direct, nested and package providers
// have been selected and checked. No authority is taken from the record.
pub(crate) struct ResolvedDispatcher {
    member: SourceTarget,
    root: SemanticFunction,
    arms: [SelectedArm; 3],
    grammar: CurrentGrammar,
    links: crate::named_function_text::RowGuards,
}

impl ResolvedDispatcher {
    pub(crate) fn replay(&self, text: &NamedFunctionText) -> Result<Value> {
        let calls = self.grammar.replay(text)?;
        let [copy, append] = text.package_references.as_slice() else {
            return Err(invalid("expected exact vector operations"));
        };
        let rebuild = |i: usize| -> Result<AstEnvelope> {
            let selected = &self.arms[i];
            let arm = row_projector::source_arm(
                calls[0].clone(),
                calls[i + 1].clone(),
                copy,
                &selected.entry,
                4 - i as u8,
                selected.links.as_bytes(),
            )?;
            if arm != selected.arm {
                return Err(invalid("replayed guard disagrees with selection"));
            }
            Ok(arm)
        };
        let envelope = row_projector::compose_current(
            &calls,
            copy,
            append,
            &self.links,
            [&rebuild(0)?, &rebuild(1)?, &rebuild(2)?],
        )?;
        envelope.validate_source_borrows(self.member.pair().1)?;
        let canonical = serde_json::to_value(&envelope)?;
        crate::record::validate_ast_value(&canonical)?;
        Ok(canonical)
    }

    fn function(&self, text: NamedFunctionText) -> Result<SemanticFunction> {
        let canonical_body = self.replay(&text)?;
        let body_hash = identity("llmlang-semantic-ast/v1", &canonical_body)?;
        let signature = &self.root.function_signature_hash;
        let contract = &self.root.provided_contract_hash;
        let (arch, os) = self.member.pair();
        let impl_hash = record_implementation_hash(signature, &body_hash, contract, arch, os, Some(&text))?;
        Ok(SemanticFunction {
            impl_hash,
            function_signature_hash: signature.clone(),
            provided_contract_hash: contract.clone(),
            canonical_body,
            named_text: Some(text),
            body_hash,
            arch: arch.into(),
            os: os.into(),
        })
    }

    pub(crate) fn check_record(&self, record: &SemanticFunction) -> Result<()> {
        let text = record
            .named_text
            .clone()
            .ok_or_else(|| invalid("expected named dispatcher"))?;
        if self.function(text)? != *record {
            return Err(invalid("dispatcher scope, identity or projection mismatch"));
        }
        Ok(())
    }

    fn round_trip(&self, original: &AstEnvelope) -> Result<(SemanticFunction, Vec<u8>)> {
        let f = self.function(self.grammar.render())?;
        if f.canonical_body != serde_json::to_value(original)? {
            return Err(invalid("named dispatcher disagrees with selected body"));
        }
        let row = serde_json::to_value(&f)?;
        let bytes = encode_function_in(&f.impl_hash, &row, Some(self))?;
        let (key, restored) = decode_function_in(&bytes, Some(self))?;
        if key != f.impl_hash || restored != row {
            return Err(invalid("dispatcher record changed"));
        }
        Ok((serde_json::from_value(restored)?, bytes))
    }
}

/// Interfaces are ordered as the row entry, frame, renderer and validator.
/// All eight outgoing edges must resolve in one source member publication.
pub fn prepare_current_dispatch(
    member: SourceTarget,
    original: (&Package, &str),
    interfaces: [&str; 4],
    selected: (&Package, &str),
    source_libraries: (&Package, &Package),
    input_libraries: (&Package, &Package),
    validator: (&Package, &str),
) -> Result<Witness> {
    Ok(select_current_dispatch(
        member,
        original,
        interfaces,
        selected,
        source_libraries,
        input_libraries,
        validator,
    )?
    .witness)
}

/// A checked scoped record and the exact selection which reconstructed it.
/// This type has no deserializer or public constructor from witness bytes.
/// It carries no proof of the dispatcher's contract.
pub struct SelectedDispatch {
    scope: Box<ResolvedDispatcher>,
    function: SemanticFunction,
    witness: Witness,
    graph_input: Package,
}

impl SelectedDispatch {
    /// The scope is constructed only from live selected publications. The
    /// record supplies no authority, including for its own target columns.
    pub fn encode_staged(&self, key: &str, row: &Value) -> Result<Vec<u8>> {
        let bytes = encode_function_in(key, row, Some(&self.scope))?;
        if key != self.function.impl_hash || hex::encode(&bytes) != self.selection()["scoped_record"] {
            return Err(invalid("unexpected staged dispatcher identity or encoding"));
        }
        Ok(bytes)
    }

    pub fn reopen_staged(&self, bytes: &[u8]) -> Result<(String, Value)> {
        let (key, row) = decode_function_in(bytes, Some(&self.scope))?;
        if self.encode_staged(&key, &row)? != bytes {
            return Err(invalid("dispatcher changed during staged replay"));
        }
        Ok((key, row))
    }

    // Bind the one contextual row to its original provider tables. Stamping
    // alone changes version and binding columns. Verification history is
    // pruned by the normal projection and never supplies semantic authority.
    pub(crate) fn check_graph(&self, package: &Package, owner: &str) -> Result<()> {
        let expected = &self.graph_input;
        let id = self.selection()["candidate"]["interface"].as_str()
            .ok_or_else(|| invalid("missing dispatcher interface"))?;
        let name = expected.tables["interfaces"][id]["name"].as_str()
            .and_then(|n| n.rsplit_once('.')).map(|(n,_)| n);
        if name != Some(owner) || !package.is_unified_profile() || package.manifest != expected.manifest
            || expected.tables.iter().any(|(table, rows)| {
                !matches!(table.as_str(), "bindings" | "versions" | "verification_obligations" | "verification_runs")
                    && package.tables.get(table) != Some(rows)
            })
        {
            return Err(invalid("dispatcher graph differs from selected input"));
        }
        if !package.tables["versions"].is_empty() || !package.tables["bindings"].is_empty() {
            let mut versions = package.tables["versions"].keys();
            let version = versions.next().ok_or_else(|| invalid("missing dispatcher version"))?;
            let mut bindings = Vec::new();
            for row in expected.tables["bindings"].values() {
                let mut row = row.clone();
                row["version_hash"] = json!(version);
                bindings.push(row);
            }
            bindings.push(json!({"version_hash":version,"interface_hash":id,
                "arch":self.function.arch,"os":self.function.os,"impl_hash":self.function.impl_hash}));
            if versions.next().is_some() || bindings.len() != package.tables["bindings"].len()
                || bindings.iter().any(|r| !package.tables["bindings"].values().any(|v| v==r))
            {
                return Err(invalid("dispatcher binding set changed"));
            }
        }
        Ok(())
    }

    // The private codec cannot install evidence, even when it does not
    // affect the selected manifest. Preserve the exact input history.
    pub(crate) fn check_staged_history(&self, package: &Package) -> Result<()> {
        for table in ["verification_obligations", "verification_runs"] {
            if package.tables.get(table) != self.graph_input.tables.get(table) {
                return Err(invalid("private dispatcher evidence changed"));
            }
        }
        Ok(())
    }

    pub fn function(&self) -> &SemanticFunction {
        &self.function
    }
    pub fn selection(&self) -> &Value {
        &self.witness.selection
    }
}

pub fn select_current_dispatch(
    member: SourceTarget,
    original: (&Package, &str),
    interfaces: [&str; 4],
    selected: (&Package, &str),
    source_libraries: (&Package, &Package),
    input_libraries: (&Package, &Package),
    validator: (&Package, &str),
) -> Result<SelectedDispatch> {
    let [interface, frame, renderer, predicate] = interfaces;
    let origin = Publication::new(original.0, original.1)?;
    let root = origin.select(interface)?;
    if root.function_signature_hash
        != crate::signature::digest(&original.0.manifest, row_projector::SIGNATURE)
        || root.provided_contract_hash != ast::empty_length_contract()
    {
        return Err(invalid("wrong dispatcher boundary"));
    }
    let text = root
        .named_text
        .as_ref()
        .ok_or_else(|| invalid("unnamed dispatcher"))?;
    let mut calls = text
        .row_projector_calls()?
        .ok_or_else(|| invalid("missing dispatch calls"))?;
    let links = text
        .row_guards()?
        .ok_or_else(|| invalid("missing dispatch links"))?;
    let [copy, append] = text.package_references.as_slice() else {
        return Err(invalid("missing vector operations"));
    };
    let target = Publication::for_target(selected.0, selected.1, Some(member))?;
    let vectors = target.vector_dependency(source_libraries.0)?;
    let builtin = vectors.primitive_dependency(source_libraries.1)?;
    let providers = Providers { vectors, builtin };
    let select = |api, input| select_arm(member, original, (interface, api), &target, input);
    let arms = [
        select(frame, Input::Frame(input_libraries.0))?,
        select(renderer, Input::Reserved(input_libraries))?,
        select(predicate, Input::Validator(validator.0, validator.1))?,
    ];
    let mut graph = Graph {
        origin: &origin,
        target: &target,
        active: BTreeSet::new(),
        mapped: BTreeMap::new(),
    };
    for (slot, call) in calls.iter_mut().enumerate() {
        if let Some(arm) = slot.checked_sub(1).and_then(|i| arms.get(i)) {
            let Some(S::Return {
                value: E::DirectCall { reference, .. },
            }) = arm.arm.body.statements.last()
            else {
                return Err(invalid("missing terminal provider"));
            };
            if arm.selection["original_rewrite"] != call.impl_hash
                || reference.required_contract_hash != call.required_contract_hash
            {
                return Err(invalid(
                    "provider does not implement selected dispatch slot",
                ));
            }
            *call = reference.clone();
        } else {
            call.impl_hash = graph.provider(call)?;
        }
    }
    let direct = calls
        .iter()
        .map(|call| call.impl_hash.clone())
        .collect::<BTreeSet<_>>();
    if direct.len() != calls.len() {
        return Err(invalid("aliased dispatcher provider"));
    }
    let mut expected = graph.mapped.values().cloned().collect::<BTreeSet<_>>();
    for arm in &arms {
        expected.extend(arm.expected.iter().cloned());
    }
    let envelope = row_projector::compose_current(
        &calls,
        copy,
        append,
        &links,
        [&arms[0].arm, &arms[1].arm, &arms[2].arm],
    )?;
    let (_, os) = member.pair();
    envelope.validate_source_borrows(os)?;
    let body = &envelope.body;
    let (source, helpers) =
        control::lower(&target, &providers, &body.parameters, &body.statements)?;
    if helpers.keys().ne(expected.iter()) || !direct.is_subset(&expected) {
        return Err(invalid("incomplete dispatcher provider resolution"));
    }
    let grammar = CurrentGrammar::derive(
        text,
        &calls,
        arms.each_ref().map(|a| (&a.entry, a.links.as_str())),
    )?;
    let scope = ResolvedDispatcher {
        member,
        root: root.clone(),
        arms,
        grammar,
        links,
    };
    let (restored, bytes) = scope.round_trip(&envelope)?;
    #[cfg(test)]
    scope.reject_mutations(&restored, &bytes);
    let function = restored.clone();
    let projection = restored.canonical_body;
    let body_hash = restored.body_hash;
    let candidate = restored.impl_hash;
    let record = hex::encode(bytes);
    let inputs = scope.arms.each_ref().map(|a| {
        let mut provenance = a.selection.clone();
        // The combined body carries the only scan. Keep the input provenance.
        provenance.as_object_mut().unwrap().remove("projection");
        provenance
    });
    let witness = Witness {
        source,
        selection: json!({
            "member":member.pair(),"original":root.impl_hash,"publication":original.1,
            "scoped_record":record,"candidate":{"body":body_hash,"implementation":candidate,"signature":root.function_signature_hash,
                "contract":root.provided_contract_hash,"interface":interface},
            "projection":projection,"inputs":inputs,"calls":calls,"helpers":helpers,
            "selected":target.provenance()?,(VECTOR_PROVIDER_KEY):providers.vectors.provenance()?,
            (PRIMITIVE_KEY):providers.builtin.provenance()?,"execution":"Unsupported","published":false
        }),
    };
    let mut graph_input = selected.0.clone();
    let signature = original.0.function_signature(&json!({"function_signature_hash":root.function_signature_hash}))?;
    if graph_input.stage_function_signature(&signature.typed)? != root.function_signature_hash {
        return Err(invalid("dispatcher prototype mismatch"));
    }
    let revision = original.0.tables["interfaces"].get(interface)
        .ok_or_else(|| invalid("dispatcher interface missing"))?;
    if graph_input.tables.get_mut("interfaces").unwrap().insert(interface.to_owned(), revision.clone())
        .is_some_and(|old| old != *revision)
        || graph_input.tables.get_mut("functions").unwrap().insert(function.impl_hash.clone(), json!(function)).is_some() {
        return Err(invalid("conflicting dispatcher revision"));
    }
    Ok(SelectedDispatch { function, witness, scope: Box::new(scope), graph_input })
}

#[cfg(test)]
impl ResolvedDispatcher {
    fn reject_mutations(&self, f: &SemanticFunction, bytes: &[u8]) {
        use crate::record::wire::SemanticFunctionRecord;
        use prost::Message;
        assert!(f.validate().is_err());
        assert!(decode_function_in(bytes, None).is_err());
        let mut extra = bytes.to_vec();
        extra.extend_from_slice(&[0xf8, 0x07, 1]);
        assert!(decode_function_in(&extra, Some(self)).is_err());
        assert!(decode_function_in(&bytes[..bytes.len() - 1], Some(self)).is_err());
        for case in [
            "member",
            "arch",
            "contract",
            "signature",
            "body",
            "implementation",
            "named",
            "guard",
            "reader",
            "loan",
            "transfer",
            "append",
            "package",
            "version",
        ] {
            let mut record = SemanticFunctionRecord::decode(bytes).unwrap();
            let named = record.canonical_text.as_mut().unwrap();
            let text = named.text.as_mut().unwrap();
            let replace = |s: &mut String, a: &str, b: &str| {
                let edited = s.replacen(a, b, 1);
                assert_ne!(*s, edited, "missing control {a}");
                *s = edited;
            };
            let refs = self.grammar.replay(f.named_text.as_ref().unwrap()).unwrap();
            match case {
                "member" => {
                    record.os = Some(
                        if f.os == "c-lang" {
                            "rust-lang"
                        } else {
                            "c-lang"
                        }
                        .into(),
                    )
                }
                "arch" => record.arch = Some("x86_64".into()),
                "contract" => record.provided_contract_hash = Some("0".repeat(64)),
                "signature" => record.function_signature_hash = Some("0".repeat(64)),
                "body" => record.body_hash = Some("0".repeat(64)),
                "implementation" => record.impl_hash = Some("0".repeat(64)),
                "named" => text.push(' '),
                "guard" => replace(
                    text,
                    &self.arms[1].entry.impl_hash,
                    &self.arms[0].entry.impl_hash,
                ),
                "reader" => replace(text, &refs[0].impl_hash, &refs[1].impl_hash),
                "loan" => replace(text, &refs[7].impl_hash, &refs[0].impl_hash),
                "transfer" => replace(text, "return call", "call"),
                "append" => replace(text, "extend_from_slice", "to_vec"),
                "package" => named.package_references.reverse(),
                "version" => named.version = Some(999),
                _ => unreachable!(),
            }
            assert!(
                decode_function_in(&record.encode_to_vec(), Some(self)).is_err(),
                "{case}"
            );
        }
        let mut changed = serde_json::to_value(f).unwrap();
        changed["canonical_body"]["body"]["statements"][19]["condition"]["operand"]["arguments"]
            [1]["id"] = json!(15);
        assert!(encode_function_in(&f.impl_hash, &changed, Some(self)).is_err());
        eprintln!("{} scoped replay rejected context-free use, noncanonical bytes, changed metadata, syntax, providers and aliased AST",f.os);
    }
}
