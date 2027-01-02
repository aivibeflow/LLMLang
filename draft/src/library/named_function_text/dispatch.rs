//! Print from the named tree and check that the printed program replays.
use super::{compound, NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{canonical_ast::dispatch, invalid, Result};
use serde_json::Value;
use crate::canonical_ast::ordinary_run_frame::Acquisition;

impl NamedFunctionText {
    pub fn from_dispatch(
        source: &str,
        sig: &str,
        lookup: &dispatch::Lookup<'_>,
        provider: &dispatch::Provider<'_>,
        input: Acquisition<'_>,
    ) -> Result<(Self, Value)> {
        let block = compound::parse(source)?;
        let original = dispatch::project(sig, &block, lookup, provider, input)?;
        let text = compound::render(&block)?;
        let named = Self {
            version: TEXT_VERSION,
            text,
            scalar_signature: Some(sig.into()),
            scalar_references: original.direct,
            package_references: original.imports,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        if named
            .dispatch_body(crate::canonical_ast::file_open_active::open_contract(), Acquisition::Body(&original.ast))?
            .as_ref()
            != Some(&original.ast)
        {
            return Err(invalid("stream text changed typed body"));
        }
        Ok((named, original.ast))
    }
    pub(super) fn dispatch_body(&self, contract: &str, input: Acquisition<'_>) -> Result<Option<Value>> {
        let Some(sig) = self
            .scalar_signature
            .as_deref()
            .filter(|s| dispatch::candidate(s))
        else {
            return Ok(None);
        };
        if sig.ends_with(" -> ExitStatus") && !self.package_references.is_empty() {
            return Ok(None);
        }
        if !self
            .scalar_references
            .iter()
            .any(|r| matches!(r, ScalarReference::RecordDirect { .. }))
            && !self
                .package_references
                .iter()
                .any(|call| call.required_contract_hash != crate::canonical_ast::file_open_active::open_contract())
        {
            return Ok(None);
        }
        if self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
            || !dispatch::assurance::admitted(contract, sig.ends_with(" -> ExitStatus"))
        {
            return Err(invalid("invalid stream metadata"));
        }
        let block = compound::parse(&self.text)?;
        compound::check_canonical(&block, &self.text)?;
        let p = dispatch::project(
            sig,
            &block,
            &|pin| {
                self.scalar_references
                    .iter()
                    .find_map(|r| match r {
                        ScalarReference::RecordDirect {
                            reference,
                            signature,
                        } if reference == pin => Some(signature.clone()),
                        _ => None,
                    })
                    .ok_or_else(|| invalid("missing stream pin"))
            },
            &|name| {
                self.package_references
                    .iter()
                    .find(|c| c.qualified_interface == name)
                    .map(|r| (r.clone(), quote::format_ident!("provider")))
                    .ok_or_else(|| invalid("missing stream provider"))
            },
            input,
        )?;
        if p.direct != self.scalar_references || p.imports != self.package_references {
            return Err(invalid("changed stream references"));
        }
        Ok(Some(p.ast))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{canonical_ast::file_open_active::open_contract, semantic_identity::body_hash};

    const COMMAND: &str = "(n: USize, cmd: ByteSlice, a: ByteSlice, b: ByteSlice, c: ByteSlice, d: ByteSlice, e: ByteSlice, f: ByteSlice) -> I32";
    fn source() -> String {
        format!(
            r#"{{
          let argc = slice::len(argv);
          if argc == 0 {{ return 1; }}
          let word = &argv[0][..];
          call("{}", "{open_contract()}", argc, word, word, word, word, word, word, word)
        }}"#,
            "3".repeat(64)
        )
    }
    fn replay(text: &str) -> Result<(NamedFunctionText, Value)> {
        NamedFunctionText::from_dispatch(
            text,
            "(argv: LaunchArgs) -> ExitStatus",
            &|_| dispatch::signature(COMMAND),
            &|_| Err(invalid("unexpected package call")),
            Acquisition::Unresolved,
        )
    }
    #[test]
    fn renamed_dispatch_operands_replay_typed_imports() -> Result<()> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/bootstrap_spg_framing");
        let package = crate::load(&root, crate::SUPPORTED_LANGUAGE_VERSIONS, Default::default())?;
        let row = package.tables["functions"].values().find(|row| {
            row["canonical_body"]["body"]["kind"] == dispatch::KIND
                && !dispatch::launch(&row["canonical_body"])
        }).unwrap();
        let mut named: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
        let contract = row["provided_contract_hash"].as_str().unwrap();
        assert_eq!(named.dispatch_body(contract, Acquisition::Unresolved)?.unwrap(), row["canonical_body"]);
        for (old, new) in [
            ("stdlib.io.stdin", "stdlib.ports.source"),
            ("stdlib.io.stdout", "stdlib.ports.sink"),
            ("stdlib.io.open", "stdlib.devices.start"),
            ("stdlib.io.read", "stdlib.next"),
            ("stdlib.io.write_all", "stdlib.outputs.send"),
        ] {
            named.text = named.text.replace(&old.replace('.', "::"), &new.replace('.', "::"));
            let call = named.package_references.iter_mut()
                .find(|call| call.qualified_interface == old).unwrap();
            call.qualified_interface = new.to_owned();
            call.required_interface_hash = crate::semantic_identity::interface_hash(
                new, &call.required_contract_hash, &call.function_signature_hash,
            )?;
        }
        named.package_references.sort_by(|a, b| a.qualified_interface.cmp(&b.qualified_interface));
        let ast = named.dispatch_body(contract, Acquisition::Unresolved)?.unwrap();
        assert_eq!(dispatch::decode(&ast)?.1, named.package_references);
        assert_ne!(body_hash(&ast)?, body_hash(&row["canonical_body"])?);
        let mut changed = named.clone();
        let mut rows = package.tables["function_signatures"].clone();
        let index = changed.package_references.iter()
            .position(|r| r.qualified_interface == "stdlib.next").unwrap();
        let old = &named.package_references[index];
        let manifest = crate::canonical_ast::file_acquisition::manifest();
        let text = package.tables["function_signatures"][&old.function_signature_hash]["function_signature_content"].as_str().unwrap();
        let mut typed = crate::resolve_function_signature(&manifest, &old.function_signature_hash, text)?.typed;
        typed["parameters"][0]["name"] = serde_json::json!("channel");
        typed["parameters"][1]["name"] = serde_json::json!("payload");
        let signature = crate::function_signature_text(&typed)?;
        let requirement = |rows: &mut crate::Rows, rule: &str, text: String|
            crate::canonical_ast::ordinary_run_frame::test_requirement(
                rows, "stdlib", "next", &crate::semantic_identity::ensures_contract(rule), text,
            );
        changed.package_references[index] = requirement(&mut rows, "read_writes_prefix(payload)", signature.clone())?;
        let retained = changed.dispatch_body(contract, Acquisition::Signatures(&rows))?.unwrap();
        assert_eq!(dispatch::decode(&retained)?.1, changed.package_references);
        assert_eq!(changed.dispatch_body(contract, Acquisition::Body(&retained))?.unwrap(), retained);
        assert!(dispatch::uses_file(&changed.package_references[index], &retained)?);
        assert!(changed.dispatch_body(contract, Acquisition::Unresolved).is_err());
        let mut missing = retained.clone();
        let node = missing["body"]["imports"][index].as_object_mut().unwrap();
        assert_eq!(node.remove("read_signature").unwrap(), signature);
        assert!(dispatch::decode(&missing).is_err());
        missing["body"]["imports"][index]["read_signature"] = serde_json::json!(text);
        assert!(dispatch::decode(&missing).is_err());
        for rule in ["read_writes_prefix(dst)", "read_writes_prefix(channel)"] {
            changed.package_references[index] = requirement(&mut rows, rule, signature.clone())?;
            assert!(changed.dispatch_body(contract, Acquisition::Signatures(&rows)).is_err());
        }
        typed["parameters"][1]["type"] = serde_json::json!("&[U8]");
        changed.package_references[index] = requirement(
            &mut rows, "read_writes_prefix(payload)", crate::function_signature_text(&typed)?,
        )?;
        assert!(changed.dispatch_body(contract, Acquisition::Signatures(&rows)).is_err());
        // Replay selected bodies separately from the catalog membership check.
        let provider = crate::load(
            &root.with_file_name("stdlib"), crate::SUPPORTED_LANGUAGE_VERSIONS, Default::default(),
        )?;
        let selected = |name: &str| {
            let (pin, _) = provider.tables["interfaces"].iter()
                .find(|(_, api)| api["name"] == name).unwrap();
            let binding = provider.tables["bindings"].values().find(|b|
                b["interface_hash"] == *pin && b["arch"] == "x86_64" && b["os"] == "linux"
            ).unwrap();
            &provider.tables["functions"][binding["impl_hash"].as_str().unwrap()]
        };
        let caller = serde_json::json!({"canonical_body":ast, "named_text":named});
        for (name, original) in [
            ("stdlib.ports.source", "stdlib.io.stdin"),
            ("stdlib.ports.sink", "stdlib.io.stdout"),
            ("stdlib.devices.start", "stdlib.io.open"),
            ("stdlib.next", "stdlib.io.read"),
            ("stdlib.outputs.send", "stdlib.io.write_all"),
        ] {
            let call = named.package_references.iter().find(|r| r.qualified_interface == name).unwrap();
            dispatch::check_provider(&provider, &caller, call, selected(original))?;
            if original == "stdlib.io.stdin" || original == "stdlib.io.stdout" {
                let other = if original == "stdlib.io.stdin" { "stdlib.io.stdout" } else { "stdlib.io.stdin" };
                assert!(dispatch::check_provider(&provider, &caller, call, selected(other)).is_err());
            }
            assert!(dispatch::check_provider(&provider, &caller, call, selected("stdlib.io.write")).is_err());
        }
        // One zero-argument call cannot stand for both directions, even
        // when its prototype and contract are identical at both sites.
        let mut mixed = named.clone();
        mixed.text = mixed.text.replace("stdlib::ports::sink", "stdlib::ports::source");
        mixed.package_references.retain(|call| call.qualified_interface != "stdlib.ports.sink");
        assert!(mixed.dispatch_body(contract, Acquisition::Unresolved).unwrap_err().to_string()
            .contains("inconsistent standard stream receiver uses"));
        let mut broken = named.clone();
        broken.text = broken.text.replace("stdlib::next(&mut file", "stdlib::next(&file");
        assert_ne!(broken.text, named.text);
        assert!(broken.dispatch_body(contract, Acquisition::Unresolved).is_err());
        let read = named.package_references.iter_mut()
            .find(|call| call.qualified_interface == "stdlib.next").unwrap();
        read.required_contract_hash = open_contract().into();
        read.required_interface_hash = crate::semantic_identity::interface_hash(
            &read.qualified_interface, open_contract(), &read.function_signature_hash,
        )?;
        assert!(named.dispatch_body(contract, Acquisition::Unresolved).is_err());
        Ok(())
    }

    #[test]
    fn dispatch_alpha_renaming_only_changes_named_text() {
        let (a, ast) = replay(&source()).unwrap();
        let (b, other) = replay(&source().replace("word", "subcommand")).unwrap();
        assert!(a.text.contains("let word ="));
        assert!(b.text.contains("let subcommand ="));
        assert_eq!(ast, other);
        assert_eq!(a.project(open_contract()).unwrap(), ast);
        let (_, changed) = replay(&source().replace("return 1", "return 2")).unwrap();
        assert_ne!(body_hash(&ast).unwrap(), body_hash(&changed).unwrap());
        let mut broken = ast;
        broken["body"]["steps"][0][2]["Slot"] = serde_json::json!(100);
        assert!(body_hash(&broken).is_err());
    }
    #[test]
    fn dispatch_zero_fill_tracks_typed_operands_and_total_storage() -> Result<()> {
        let with = |init: &str| source().replace("let word", &format!("let scratch = {init}; let word"));
        let project = |init: &str| -> Result<_> {
            let text = with(init);
            let (named, ast) = replay(&text)?;
            let projection = dispatch::project(
                "(argv: LaunchArgs) -> ExitStatus",
                &compound::parse(&named.text)?,
                &|_| dispatch::signature(COMMAND),
                &|_| Err(invalid("unexpected package call")),
                Acquisition::Unresolved,
            )?;
            assert_eq!(projection.ast, ast);
            let code = projection.code;
            Ok((ast, quote::quote!(#code).to_string()))
        };
        let original = project("[0_u8; 19]")?;
        for equivalent in ["[0u8; 19]", "[0x00u8; 0x13]", r"[b'\0'; 19usize]"] {
            assert_eq!(project(equivalent)?, original);
        }
        let resized = project("[0u8; 23]")?;
        assert_ne!(resized.0, original.0);
        assert_ne!(resized.1, original.1);
        for invalid in [
            "[1u8; 19]", "[0u16; 19]", "[0; 19]", "[next(); 19]",
            "[0_u8; 19u8]", "[0_u8; 0]", "[0u8; next()]",
            "[0u8; 4194290]; let extra = [0u8; 15]",
        ] {
            assert!(replay(&with(invalid)).is_err(), "{invalid}");
        }
        Ok(())
    }

    #[test]
    fn dispatch_requires_scoped_operands_and_matching_pins() {
        for changed in [
            source().replace("argc, word", "word, word"),
            source().replace("argv[0]", "unknown[0]"),
            source().replace(open_contract(), &"a".repeat(64)),
            source().replace("let word", "let buffer = [0_u8; 4194305]; let word"),
            source().replace(
                "let word = &argv[0][..];",
                "let mut buffer = [0_u8; 12]; let word = &buffer[..]; buffer[0] = 1;",
            ),
        ] {
            assert!(replay(&changed).is_err());
        }
        let (mut named, _) = replay(&source()).unwrap();
        named.text = named.text.replace(&"3".repeat(64), &"4".repeat(64));
        assert!(named.project(open_contract()).is_err());
    }
}
