//! Preserve one exact qualified bootstrap stdio tail call for comparison.
use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{
        bootstrap_stdio_forward::{Forward, Operation},
        PackageCall,
    },
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

impl NamedFunctionText {
    pub fn from_bootstrap_stdio_forward(
        source: &str,
        signature: &FunctionSignature,
        call: PackageCall,
    ) -> Result<(Self, Value)> {
        let operation = Forward::project(source, signature, call.clone())?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text: operation.operation.canonical_source(),
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: vec![call],
                scalar_signature: Some(operation.checked_signature()?),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            operation.canonical_body()?,
        ))
    }

    pub(super) fn bootstrap_stdio_forward_body(&self) -> Result<Option<Value>> {
        let [call] = self.package_references.as_slice() else {
            return Ok(None);
        };
        let Some(operation) = Operation::from_interface(&call.qualified_interface) else {
            return Ok(None);
        };
        let Some(prototype) = self
            .scalar_signature
            .as_deref()
            .filter(|text| text.starts_with("safe ") && text.contains(" -> {\"result\":["))
        else {
            return Ok(None);
        };
        if self.version != TEXT_VERSION
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || !self.scalar_references.is_empty()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
            || self.text != operation.canonical_source()
        {
            return Err(invalid("invalid named bootstrap stdio forward envelope"));
        }
        let signature = crate::resolve_function_signature(
            &crate::canonical_ast::file_acquisition::manifest(),
            &call.function_signature_hash,
            prototype,
        )?;
        Forward::project(&self.text, &signature, call.clone())?
            .canonical_body()
            .map(Some)
    }
}

#[test]
fn active_bootstrap_stdio_named_comparison_preserves_selected_result_and_operands() -> Result<()> {
    use crate::{canonical_ast::bootstrap_stdio_forward::EMPTY, semantic_identity, Package};
    use serde_json::json;

    let manifest = crate::canonical_ast::file_acquisition::manifest();
    let mut package = Package::empty(manifest.clone()).as_unified_profile()?;
    for operation in [
        Operation::Stdin,
        Operation::Stdout,
        Operation::Read,
        Operation::WriteAll,
    ] {
        let required = if operation == Operation::Read {
            "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907"
        } else {
            EMPTY
        };
        let mut forward = Forward {
            operation,
            file: "12".repeat(32),
            transfer_error: (operation == Operation::WriteAll).then(|| "34".repeat(32)),
            call: PackageCall {
                package_slot: "stdlib".into(),
                qualified_interface: operation.interface().into(),
                function_signature_hash: String::new(),
                required_interface_hash: String::new(),
                required_contract_hash: required.into(),
            },
        };
        let prototype = forward.checked_signature()?;
        let signature = crate::parse_function_signature(&manifest, &prototype)?;
        forward.call.function_signature_hash =
            package.stage_function_signature(&signature.typed)?;
        forward.call.required_interface_hash = semantic_identity::interface_hash(
            operation.interface(),
            required,
            &forward.call.function_signature_hash,
        )?;
        let (text, ast) = NamedFunctionText::from_bootstrap_stdio_forward(
            &operation.canonical_source(),
            &signature,
            forward.call.clone(),
        )?;
        assert_eq!(Forward::from_body(&ast)?, forward);
        assert_eq!(text.project(EMPTY)?, ast);
        assert!(NamedFunctionText::from_bootstrap_stdio_forward(
            "{ stdlib::io::read(dst, file) }",
            &signature,
            forward.call.clone()
        )
        .is_err());
        let mut changed = ast.clone();
        changed["body"]["return"] = json!("replace_error_channel");
        assert!(Forward::from_body(&changed).is_err());
        let mut changed = text.clone();
        changed.package_references[0].required_contract_hash = "56".repeat(32);
        assert!(changed.project(EMPTY).is_err());
    }
    Ok(())
}
