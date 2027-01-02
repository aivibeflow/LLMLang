//! Print from the named tree and check that the printed program replays.
use super::{compound, NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{canonical_ast::dispatch, invalid, Result};
use serde_json::Value;
use crate::canonical_ast::io_selection::Acquisition;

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
