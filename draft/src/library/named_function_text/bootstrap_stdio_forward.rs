//! Preserve one exact qualified bootstrap stdio tail call for comparison.
use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{
        bootstrap_stdio_forward::{Forward, Operation},
        PackageCall,
    },
    invalid, FunctionSignature, Result,
};
use quote::ToTokens;
use serde_json::Value;

fn explicit_stdin_return() -> String {
    let block: syn::Block = syn::parse_quote!({
        return stdlib::io::stdin();
    });
    block.to_token_stream().to_string()
}

impl NamedFunctionText {
    pub fn from_bootstrap_stdio_forward(
        source: &str,
        signature: &FunctionSignature,
        call: PackageCall,
    ) -> Result<(Self, Value)> {
        let forward = Forward::project(source, signature, call)?;
        if forward.operation == Operation::Stdin {
            return Err(invalid("stdin comparison uses only its comparison AST"));
        }
        Ok((Self::forward_text(&forward)?, forward.canonical_body()?))
    }

    fn forward_text(forward: &Forward) -> Result<Self> {
        Ok(Self {
            version: TEXT_VERSION,
            text: forward.operation.canonical_source(),
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![forward.call.clone()],
            scalar_signature: Some(forward.checked_signature()?),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        })
    }

    /// Normalize either ordinary stdin return spelling to the same named tail and typed body.
    pub fn from_bootstrap_stdin(
        source: &str,
        signature: &FunctionSignature,
        call: PackageCall,
    ) -> Result<(Self, Value)> {
        let exact: syn::Block =
            syn::parse_str(source).map_err(|_| invalid("invalid stdin source"))?;
        let normalized = if exact.to_token_stream().to_string() == explicit_stdin_return() {
            Operation::Stdin.canonical_source()
        } else {
            source.to_owned()
        };
        let forward = Forward::project(&normalized, signature, call)?;
        Ok((Self::forward_text(&forward)?, forward.stdin_body()?))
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
        let source = operation.canonical_source();
        let forward = Forward::project(&source, &signature, call.clone())?;
        if operation == Operation::Stdin {
            forward.stdin_body().map(Some)
        } else {
            forward.canonical_body().map(Some)
        }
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
        let ast = forward.canonical_body()?;
        assert_eq!(Forward::from_body(&ast)?, forward);
        let comparison_row = semantic_identity::SemanticFunction::new(
            &forward.call.function_signature_hash,
            ast.clone(),
            EMPTY,
            "x86_64",
            "linux",
        )?;
        let refusal = crate::check_semantic_record(
            crate::record::WireProfile::Unified,
            &manifest,
            "functions",
            &comparison_row.impl_hash,
            &comparison_row.to_row()?,
            true,
        )
        .unwrap_err();
        assert!(refusal
            .to_string()
            .contains("active bootstrap stdio forward is available only for comparison"));
        let text = if operation == Operation::Stdin {
            let (ordinary, lowered) = NamedFunctionText::from_bootstrap_stdin(
                &operation.canonical_source(),
                &signature,
                forward.call.clone(),
            )?;
            let (explicit, explicit_ast) = NamedFunctionText::from_bootstrap_stdin(
                "{ return stdlib::io::stdin(); }",
                &signature,
                forward.call.clone(),
            )?;
            assert_eq!(ordinary, explicit);
            assert_eq!(lowered, explicit_ast);
            assert_eq!(ordinary.version, TEXT_VERSION);
            assert_ne!(lowered, ast);
            assert!(crate::canonical_ast::bootstrap_stdio_forward::is_stdin(
                &lowered
            ));
            assert_eq!(ordinary.project(EMPTY)?, lowered);
            assert!(NamedFunctionText::from_bootstrap_stdio_forward(
                &operation.canonical_source(),
                &signature,
                forward.call.clone(),
            )
            .is_err());
            let make_row = |named, body| -> Result<_> {
                let mut row = semantic_identity::SemanticFunction::new(
                    &forward.call.function_signature_hash,
                    body,
                    EMPTY,
                    "x86_64",
                    "linux",
                )?;
                row.named_text = Some(named);
                row.validate()?;
                Ok(row)
            };
            let lhs = make_row(ordinary.clone(), lowered.clone())?;
            let rhs = make_row(explicit, explicit_ast)?;
            assert_eq!(lhs.body_hash, rhs.body_hash);
            assert_eq!(lhs.impl_hash, rhs.impl_hash);
            assert_eq!(lhs.to_row()?, rhs.to_row()?);
            assert!(make_row(ordinary.clone(), ast.clone()).is_err());
            ordinary
        } else {
            assert!(NamedFunctionText::from_bootstrap_stdin(
                &operation.canonical_source(),
                &signature,
                forward.call.clone(),
            )
            .is_err());
            let (text, comparison) = NamedFunctionText::from_bootstrap_stdio_forward(
                &operation.canonical_source(),
                &signature,
                forward.call.clone(),
            )?;
            assert_eq!(comparison, ast);
            assert_eq!(text.project(EMPTY)?, ast);
            text
        };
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
