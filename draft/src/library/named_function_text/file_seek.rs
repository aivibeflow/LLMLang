//! Named text for the exact typed Linux File.seek comparison.

use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{file_acquisition, file_seek_active, PackageCall},
    invalid,
    structure::{receiver_type, ReceiverMode},
    FunctionSignature, Result,
};
use quote::ToTokens;
use serde_json::{json, Value};

const SEEK_FROM: &str = "588c24721a1c1577df8dd71a2d227cbb0db45b07af1ed09f2e10cbd8f5f7c64a";
const IO_ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";

fn seek_prototype(signature: &Value) -> bool {
    let Some([file, from]) = signature["parameters"].as_array().map(Vec::as_slice) else {
        return false;
    };
    signature["safety"] == "safe"
        && signature.get("callable_kind").is_none()
        && signature.get("type_parameters").is_none()
        && file["name"] == "file"
        && matches!(
            receiver_type(&file["type"]),
            Some((_, ReceiverMode::Exclusive))
        )
        && from["name"] == "from"
        && from["type"] == json!({"constant_hash": SEEK_FROM})
        && signature["result"] == json!({"result": ["U64", {"constant_hash": IO_ERROR}]})
}

impl NamedFunctionText {
    /// Preserve the checked source, typed prototype and one ordinary lseek requirement.
    pub fn from_file_seek(
        source: &str,
        signature: &FunctionSignature,
        lseek: PackageCall,
    ) -> Result<(Self, Value)> {
        let body =
            file_seek_active::project(source, signature, lseek.clone(), ("x86_64", "linux"))?;
        let text = syn::parse_str::<syn::Block>(source)
            .map_err(|error| invalid(format!("invalid named File seek source: {error}")))?
            .into_token_stream()
            .to_string();
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: vec![lseek],
                scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            body,
        ))
    }

    /// Rebuild the same canonical File.seek body from the retained text and prototype.
    pub(super) fn file_seek_body(&self) -> Result<Option<Value>> {
        let Some(prototype) = self.scalar_signature.as_deref() else {
            return Ok(None);
        };
        if !prototype.contains(SEEK_FROM) || !prototype.contains(IO_ERROR) {
            return Ok(None);
        }
        let signature = crate::parse_function_signature(&file_acquisition::manifest(), prototype)?;
        if !seek_prototype(&signature.typed) {
            return Ok(None);
        }
        let [lseek] = self.package_references.as_slice() else {
            return Err(invalid("named File seek requires one lseek reference"));
        };
        let (canonical, body) = Self::from_file_seek(&self.text, &signature, lseek.clone())?;
        if canonical != *self {
            return Err(invalid("noncanonical named File seek"));
        }
        Ok(Some(body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        semantic_identity::{body_hash, SemanticFunction},
        WireProfile,
    };

    #[test]
    fn named_file_seek_rebuilds_the_typed_comparison_without_admission() -> Result<()> {
        let rows: Vec<Value> = serde_json::from_slice(&std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../packages/stdlib/functions.json"),
        )?)?;
        let source = rows
            .iter()
            .find(|row| {
                row["implHash"]
                    == "c729fde85a2014c8083955aa860635cf91685dfdb42578f348a30796bae0e174"
            })
            .and_then(|row| row["canonicalBody"].as_str())
            .expect("archived Linux File seek source");
        let packet: Value = serde_json::from_str(include_str!(
            "../../../reports/implementation-073-075-linux-lseek-review.json"
        ))?;
        let wrapper = &packet["wrapper"];
        let contract = wrapper["provided_contract_hash"].as_str().unwrap();
        let lseek = PackageCall {
            package_slot: "syscalls".into(),
            qualified_interface: "syscalls.lseek".into(),
            required_interface_hash: wrapper["interface_hash"].as_str().unwrap().into(),
            required_contract_hash: contract.into(),
            function_signature_hash: wrapper["signature_hash"].as_str().unwrap().into(),
        };
        let signature = FunctionSignature {
            typed: json!({"safety": "safe", "parameters": [
                {"name": "file", "type": {"borrow": "exclusive", "type": {
                    "struct_impl_hash": "123cf93420a8b078daad5c5c1ef8ee9e8b12ccc231260263a8dc777552d70909"}}},
                {"name": "from", "type": {"constant_hash": SEEK_FROM}}],
                "result": {"result": ["U64", {"constant_hash": IO_ERROR}]},
            }),
        };
        let (named, body) = NamedFunctionText::from_file_seek(source, &signature, lseek.clone())?;
        let restored: NamedFunctionText = serde_json::from_value(serde_json::to_value(&named)?)?;
        assert_eq!(restored, named);
        assert_eq!(restored.package_references, [lseek.clone()]);
        assert_eq!(restored.file_seek_body()?, Some(body.clone()));
        assert_eq!(restored.project(contract)?, body);
        assert_eq!(
            body_hash(&body)?,
            "cd4d3aee2b94e83cf0b2bf11a659444e4b7d5fd668b82f0884c0ebac1b8fe16b"
        );

        let mut changed = restored.clone();
        changed.package_references.push(lseek.clone());
        assert!(changed.project(contract).is_err());
        let mut changed = restored.clone();
        changed.package_references.clear();
        assert!(changed.file_seek_body().is_err());
        let mut changed = restored.clone();
        changed.package_references[0].qualified_interface = "syscalls.close".into();
        assert!(changed.file_seek_body().is_err());
        let mut changed = restored.clone();
        changed.package_references[0].package_slot = "builtin".into();
        assert!(changed.project(contract).is_err());
        let mut unrelated = restored.clone();
        unrelated.scalar_signature = Some(wrapper["signature"].as_str().unwrap().into());
        assert_eq!(unrelated.file_seek_body()?, None);
        let mut unrelated = restored.clone();
        unrelated.scalar_signature = unrelated.scalar_signature.map(|prototype| {
            prototype.replace("\"borrow\":\"exclusive\"", "\"borrow\":\"shared\"")
        });
        assert_ne!(unrelated.scalar_signature, restored.scalar_signature);
        assert_eq!(unrelated.file_seek_body()?, None);
        let mut changed = restored.clone();
        changed.scalar_signature = None;
        assert!(changed.project(contract).is_err());
        let mut changed = restored.clone();
        changed.record_constructor_type_hash = Some("a1".repeat(32));
        assert!(changed.project(contract).is_err());
        let mut changed = restored.clone();
        changed.text = changed.text.replace("- 29i64", "- 28i64");
        assert_ne!(changed.text, restored.text);
        assert!(changed.project(contract).is_err());
        let mut changed = restored.clone();
        changed.text.push(' ');
        assert!(changed.project(contract).is_err());

        let manifest = file_acquisition::manifest();
        let mut package = crate::Package::empty(manifest.clone()).as_unified_profile()?;
        let hash = package.stage_function_signature(&signature.typed)?;
        let mut function = SemanticFunction::new(&hash, body, contract, "x86_64", "linux")?;
        function.named_text = Some(restored);
        function.validate()?;
        let row = function.to_row()?;
        for published in [false, true] {
            let error = crate::check_semantic_record(
                WireProfile::Unified,
                &manifest,
                "functions",
                &function.impl_hash,
                &row,
                published,
            )
            .unwrap_err();
            assert!(error
                .to_string()
                .contains("typed File seek requires checked native caller and ownership evidence"));
        }
        Ok(())
    }
}
