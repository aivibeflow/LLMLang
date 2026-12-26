//! Explicit named-text replay for the closed Linux read_exact candidate.

use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{
        file_read_exact_candidate::{self, FileReadExactCandidate},
        file_transfer::FileTransfer,
        DirectCall,
    },
    invalid, FunctionSignature, Manifest, Result,
};

/// The candidate uses the current callable-effects profile and registry.
fn check_profile(manifest: &Manifest) -> Result<()> {
    if manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || manifest.language_component_registry_digest
            != crate::language_component_registry_digest()
        || !manifest.dependencies.is_empty()
    {
        return Err(invalid(
            "File read_exact named projection requires the current callable-effects profile",
        ));
    }
    Ok(())
}

impl NamedFunctionText {
    /// Project the authored local reader and exact ordered loop for preflight.
    pub fn project_file_read_exact_candidate(
        manifest: &Manifest,
        source: &str,
        signature: &FunctionSignature,
        selected: DirectCall,
    ) -> Result<Self> {
        check_profile(manifest)?;
        Self::from_file_read_exact_candidate(manifest, source, signature, selected)
            .map(|(named, _)| named)
    }

    /// Rebuild the comparison-only typed loop from named text and exact selected declarations.
    pub fn replay_file_read_exact_candidate(
        &self,
        manifest: &Manifest,
        signature: &FunctionSignature,
        selected: &DirectCall,
        transfer: &FileTransfer,
    ) -> Result<serde_json::Value> {
        check_profile(manifest)?;
        let signature_text = crate::function_signature_text(&signature.typed)?;
        if self.scalar_signature.as_deref() != Some(signature_text.as_str()) {
            return Err(invalid(
                "File read_exact named prototype differs from the selected declaration",
            ));
        }
        let operation = self.file_read_exact_candidate(manifest)?;
        operation.check_reader(selected, transfer)?;
        let body = operation.canonical_body()?;
        if FileReadExactCandidate::from_body(&body)? != operation {
            return Err(invalid(
                "File read_exact named loop could not be reconstructed",
            ));
        }
        Ok(body)
    }

    /// Prepare standard named text for the comparison candidate and its local reader.
    fn from_file_read_exact_candidate(
        manifest: &Manifest,
        source: &str,
        signature: &FunctionSignature,
        reader: DirectCall,
    ) -> Result<(Self, FileReadExactCandidate)> {
        let signature_text = crate::function_signature_text(&signature.typed)?;
        if crate::parse_function_signature(manifest, &signature_text)? != *signature {
            return Err(invalid(
                "inconsistent named File read_exact candidate signature",
            ));
        }
        let (text, operation) =
            file_read_exact_candidate::project_source(&signature.typed, source, Some(reader))?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: Vec::new(),
                scalar_signature: Some(signature_text),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            operation,
        ))
    }

    /// Reconstruct the candidate from named text and its typed prototype alone.
    fn file_read_exact_candidate(&self, manifest: &Manifest) -> Result<FileReadExactCandidate> {
        if self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || !self.package_references.is_empty()
            || !self.scalar_references.is_empty()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid("invalid named File read_exact candidate envelope"));
        }
        let prototype = self
            .scalar_signature
            .as_deref()
            .ok_or_else(|| invalid("missing named File read_exact candidate prototype"))?;
        let signature = crate::parse_function_signature(manifest, prototype)?;
        if crate::function_signature_text(&signature.typed)? != prototype {
            return Err(invalid(
                "noncanonical named File read_exact candidate prototype",
            ));
        }
        let (text, operation) =
            file_read_exact_candidate::project_source(&signature.typed, &self.text, None)?;
        if text != self.text {
            return Err(invalid("noncanonical named File read_exact candidate text"));
        }
        Ok(operation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{file_acquisition, file_transfer::FileTransfer, PackageCall};
    use crate::{semantic_identity::SemanticFunction, Package};
    use serde_json::{json, Value};

    const ARCHIVE: &str = "f6b04326d0dd27a4d97620f5e6db2e840b4063a1eea3e97f685f10afb3a10496";
    const ARCHIVE_READ: &str = "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc";
    const ARCHIVE_FILE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
    const ARCHIVE_ERROR: &str = "8d4877a2a761915f823c768bbc0aec04b211a6fb56f1257baec5ca1f6b39eb8f";
    const FILE: &str = "123cf93420a8b078daad5c5c1ef8ee9e8b12ccc231260263a8dc777552d70909";
    const ERROR: &str = "352142371c90d3c8ba641b4865c19352641d95d1e3817189c227a78268f577dd";
    const READ: &str = "90fe191633b62f2cb8405586009c94d3ed6c22ecb44b9bbe6058d0651bccdd2e";
    const READ_SIGNATURE: &str = "eec74cdfed96840264c98700426a5ec5862d09074308f59e438b5c76abd0ac7d";
    const READ_BODY: &str = "4459a2d1a8920767f939505665e9fae2c58a65dff571f84033bb10eb8682993a";
    const READ_INTERFACE: &str = "6b0c837ec4153365f82379cde86c322649c3dfe09f0961c212a25e64cdace5c8";
    const PLAIN: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

    fn signature(manifest: &Manifest, result: Value) -> FunctionSignature {
        let signature = crate::function_signature_text(&json!({
            "safety": "safe",
            "parameters": [
                {"name": "file", "type": {"borrow": "exclusive", "type": {"struct_impl_hash": FILE}}},
                {"name": "dst", "type": "&mut [U8]"}
            ],
            "result": {"result": result},
        })).unwrap();
        crate::parse_function_signature(manifest, &signature).unwrap()
    }

    fn restamp(value: &str) -> String {
        value
            .replace(ARCHIVE_FILE, FILE)
            .replace(ARCHIVE_ERROR, ERROR)
            .replace("Usize", "USize")
    }

    #[test]
    fn read_exact_candidate_recovers_named_text_and_complete_current_shape() {
        let manifest = file_acquisition::manifest();
        let mut package = Package::empty(manifest.clone())
            .as_unified_profile()
            .unwrap();
        let rows: Vec<Value> =
            serde_json::from_str(include_str!("../../../packages/stdlib/functions.json")).unwrap();
        let archive = |pin| {
            rows.iter().find(|row| row["implHash"] == pin).unwrap()["canonicalBody"]
                .as_str()
                .unwrap()
        };
        let source = restamp(archive(ARCHIVE));
        let declaration = signature(&manifest, json!(["Unit", {"struct_impl_hash": ERROR}]));
        let reader = DirectCall {
            impl_hash: READ.into(),
            required_contract_hash: file_read_exact_candidate::PREFIX_CONTRACT.into(),
        };
        let (named, operation) = NamedFunctionText::from_file_read_exact_candidate(
            &manifest,
            &source,
            &declaration,
            reader.clone(),
        )
        .unwrap();
        let body = operation.canonical_body().unwrap();
        let encoded = serde_json::to_value(&named).unwrap();
        let restored: NamedFunctionText = serde_json::from_value(encoded).unwrap();
        let recovered = restored.file_read_exact_candidate(&manifest).unwrap();
        assert_eq!(recovered, operation);
        assert_eq!(recovered.canonical_body().unwrap(), body);
        assert_eq!(FileReadExactCandidate::from_body(&body).unwrap(), operation);
        let signature_hash = package
            .stage_function_signature(&declaration.typed)
            .unwrap();
        assert!(
            SemanticFunction::new(&signature_hash, body.clone(), PLAIN, "x86_64", "linux").is_err()
        );

        let read_signature = signature(
            &manifest,
            json!([
                {"constant_hash": file_read_exact_candidate::READ_OUTCOME},
                {"constant_hash": file_read_exact_candidate::IO_ERROR},
            ]),
        );
        let (_, transfer) = NamedFunctionText::from_file_transfer(
            &restamp(archive(ARCHIVE_READ)),
            &read_signature,
            PackageCall {
                package_slot: "syscalls".into(),
                qualified_interface: "syscalls.read".into(),
                required_interface_hash:
                    "b6d5a4e68e346421c285e824941e3a7dca1714fe24db79359029436008a8df6e".into(),
                required_contract_hash: PLAIN.into(),
                function_signature_hash:
                    "68b526b5059f7a948be2372868046e3b5d74159c0427b564237bf12bfec0fa91".into(),
            },
        )
        .unwrap();
        let read_signature_hash = package
            .stage_function_signature(&read_signature.typed)
            .unwrap();
        assert_eq!(read_signature_hash, READ_SIGNATURE);
        let regenerated = SemanticFunction::new(
            &read_signature_hash,
            transfer.clone(),
            file_read_exact_candidate::PREFIX_CONTRACT,
            "x86_64",
            "linux",
        )
        .unwrap();
        assert_eq!(regenerated.body_hash, READ_BODY);
        assert_eq!(regenerated.impl_hash, READ);
        assert_eq!(
            crate::semantic_identity::interface_hash(
                "stdlib.io.read",
                file_read_exact_candidate::PREFIX_CONTRACT,
                &read_signature_hash,
            )
            .unwrap(),
            READ_INTERFACE
        );

        let mut transfer = FileTransfer::from_body(&transfer).unwrap();
        operation.check_reader(&reader, &transfer).unwrap();
        let issued = NamedFunctionText::project_file_read_exact_candidate(
            &manifest,
            &source,
            &declaration,
            reader.clone(),
        )
        .unwrap();
        let persisted = serde_json::to_vec(&issued).unwrap();
        let restored: NamedFunctionText = serde_json::from_slice(&persisted).unwrap();
        assert_eq!(
            restored
                .replay_file_read_exact_candidate(&manifest, &declaration, &reader, &transfer)
                .unwrap(),
            body,
        );
        assert!(restored.project(PLAIN).is_err());
        let mut stale_version = restored.clone();
        stale_version.version += 1;
        assert!(stale_version
            .replay_file_read_exact_candidate(&manifest, &declaration, &reader, &transfer)
            .is_err());
        let mut stale_profile = manifest.clone();
        stale_profile.language_component_registry_digest = "0".repeat(64);
        assert!(restored
            .replay_file_read_exact_candidate(&stale_profile, &declaration, &reader, &transfer)
            .is_err());
        let mut stale_text = named.clone();
        stale_text.text = stale_text.text.replace(READ, ARCHIVE_READ);
        let stale_candidate = stale_text.file_read_exact_candidate(&manifest).unwrap();
        assert!(stale_candidate.check_reader(&reader, &transfer).is_err());
        transfer.record_impl_hash = ARCHIVE_FILE.into();
        assert!(operation.check_reader(&reader, &transfer).is_err());

        for (before, after) in [
            ("& mut dst [transferred as USize ..]", "& dst [transferred as USize ..]"),
            ("transferred as USize ..", "0 as USize .."),
            ("transferred += count", "transferred += 1u64"),
            ("while transferred < length", "while transferred <= length"),
            ("UnexpectedEof", "WriteZero"),
            ("| Constant_6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47 :: EmptyRequest", ""),
            ("=> continue", "=> return Ok (())"),
            ("{ cause , transferred }", "{ cause , transferred : 0u64 }"),
        ] {
            let forged = source.replace(before, after);
            assert_ne!(forged, source, "{before}");
            assert!(NamedFunctionText::from_file_read_exact_candidate(
                &manifest, &forged, &declaration, reader.clone(),
            ).is_err(), "{before}");
        }
        let mut wrong_text = named.clone();
        wrong_text.text = wrong_text
            .text
            .replace(file_read_exact_candidate::PREFIX_CONTRACT, &"0".repeat(64));
        assert!(wrong_text.file_read_exact_candidate(&manifest).is_err());
        let mut noncanonical = named.clone();
        noncanonical.text.push(' ');
        assert!(noncanonical.file_read_exact_candidate(&manifest).is_err());
        let mut wrong_type = named.clone();
        wrong_type.scalar_signature = wrong_type
            .scalar_signature
            .map(|prototype| prototype.replace("&mut [U8]", "&[U8]"));
        assert!(wrong_type.file_read_exact_candidate(&manifest).is_err());
        let mut wrong_body = body.clone();
        wrong_body["body"]["branches"]
            .as_array_mut()
            .unwrap()
            .swap(0, 1);
        assert!(FileReadExactCandidate::from_body(&wrong_body).is_err());

        let historical_reader = DirectCall {
            impl_hash: ARCHIVE_READ.into(),
            required_contract_hash: file_read_exact_candidate::PREFIX_CONTRACT.into(),
        };
        assert!(crate::canonical_ast::file_read_exact::project(
            archive(ARCHIVE),
            &historical_reader
        )
        .is_ok());
    }
}
