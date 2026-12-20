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

fn explicit_acquisition_return(operation: Operation) -> Result<String> {
    let block: syn::Block = match operation {
        Operation::Stdin => syn::parse_quote!({
            return stdlib::io::stdin();
        }),
        Operation::Stdout => syn::parse_quote!({
            return stdlib::io::stdout();
        }),
        Operation::Read | Operation::WriteAll => {
            return Err(invalid("expected an ordinary bootstrap acquisition"))
        }
    };
    Ok(block.to_token_stream().to_string())
}

// The stored explicit return distinguishes ordinary borrowed tails from older comparisons.
fn ordinary_borrowed_text(operation: Operation) -> Option<String> {
    let block: syn::Block = match operation {
        Operation::Read => syn::parse_quote!({
            return stdlib::io::read(file, dst);
        }),
        Operation::WriteAll => syn::parse_quote!({
            return stdlib::io::write_all(file, src);
        }),
        Operation::Stdin | Operation::Stdout => return None,
    };
    Some(block.to_token_stream().to_string())
}

impl NamedFunctionText {
    pub fn from_bootstrap_stdio_forward(
        source: &str,
        signature: &FunctionSignature,
        call: PackageCall,
    ) -> Result<(Self, Value)> {
        let forward = Forward::project(source, signature, call)?;
        if forward.operation.acquisition_descriptor().is_some() {
            return Err(invalid(
                "bootstrap acquisition comparison uses only its comparison AST",
            ));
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

    /// Normalize either acquisition return spelling to the same named tail and typed body.
    pub fn from_bootstrap_acquisition(
        source: &str,
        signature: &FunctionSignature,
        call: PackageCall,
    ) -> Result<(Self, Value)> {
        let operation = Operation::from_interface(&call.qualified_interface)
            .ok_or_else(|| invalid("unknown ordinary bootstrap acquisition"))?;
        if operation.acquisition_descriptor().is_none() {
            return Err(invalid("expected an ordinary bootstrap acquisition"));
        }
        let exact: syn::Block =
            syn::parse_str(source).map_err(|_| invalid("invalid bootstrap acquisition source"))?;
        let normalized =
            if exact.to_token_stream().to_string() == explicit_acquisition_return(operation)? {
                operation.canonical_source()
            } else {
                source.to_owned()
            };
        let forward = Forward::project(&normalized, signature, call)?;
        Ok((Self::forward_text(&forward)?, forward.ordinary_body()?))
    }

    /// Recover the exact two-borrow tail while preserving comparison text identity.
    pub fn from_bootstrap_borrowed(
        source: &str,
        signature: &FunctionSignature,
        call: PackageCall,
    ) -> Result<(Self, Value)> {
        let operation = Operation::from_interface(&call.qualified_interface)
            .ok_or_else(|| invalid("unknown ordinary bootstrap interface"))?;
        let stored = ordinary_borrowed_text(operation)
            .ok_or_else(|| invalid("expected an ordinary borrowed bootstrap interface"))?;
        let source: syn::Block =
            syn::parse_str(source).map_err(|_| invalid("invalid bootstrap borrowed source"))?;
        let source = source.to_token_stream().to_string();
        let normalized = if source == stored {
            operation.canonical_source()
        } else {
            source
        };
        let forward = Forward::project(&normalized, signature, call)?;
        let mut named = Self::forward_text(&forward)?;
        named.text = stored;
        Ok((named, forward.ordinary_body()?))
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
        let ordinary_borrowed =
            ordinary_borrowed_text(operation).as_deref() == Some(self.text.as_str());
        if self.version != TEXT_VERSION
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || !self.scalar_references.is_empty()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
            || (!ordinary_borrowed && self.text != operation.canonical_source())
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
        if ordinary_borrowed || operation.acquisition_descriptor().is_some() {
            forward.ordinary_body().map(Some)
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
        let text = if operation.acquisition_descriptor().is_some() {
            let (ordinary, lowered) = NamedFunctionText::from_bootstrap_acquisition(
                &operation.canonical_source(),
                &signature,
                forward.call.clone(),
            )?;
            let (explicit, explicit_ast) = NamedFunctionText::from_bootstrap_acquisition(
                &explicit_acquisition_return(operation)?,
                &signature,
                forward.call.clone(),
            )?;
            assert_eq!(ordinary, explicit);
            assert_eq!(lowered, explicit_ast);
            assert_eq!(ordinary.version, TEXT_VERSION);
            assert_ne!(lowered, ast);
            assert_eq!(
                crate::canonical_ast::bootstrap_stdio_forward::ordinary(&lowered),
                Some(operation)
            );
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
            assert!(NamedFunctionText::from_bootstrap_acquisition(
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
            if let Some(stored) = ordinary_borrowed_text(operation) {
                let (tail, typed) = NamedFunctionText::from_bootstrap_borrowed(
                    &operation.canonical_source(),
                    &signature,
                    forward.call.clone(),
                )?;
                let (explicit, explicit_ast) = NamedFunctionText::from_bootstrap_borrowed(
                    &stored,
                    &signature,
                    forward.call.clone(),
                )?;
                assert_eq!(explicit.project(EMPTY)?, explicit_ast);
                assert_eq!(tail.project(EMPTY)?, typed);
                assert_eq!(tail.text, explicit.text);
                assert_eq!(typed, explicit_ast);
                assert_ne!(typed, ast);
                assert_ne!(tail.text, text.text);
                let mutations = match operation {
                    Operation::Read => [
                        "{ stdlib::io::read(dst, file) }",
                        "{ stdlib::io::read(file, &mut dst[1..]) }",
                        "{ Ok(stdlib::io::read(file, dst)?) }",
                    ],
                    Operation::WriteAll => [
                        "{ stdlib::io::write_all(src, file) }",
                        "{ stdlib::io::write_all(file, &src[1..]) }",
                        "{ Ok(stdlib::io::write_all(file, src)?) }",
                    ],
                    _ => unreachable!("only borrowed operands"),
                };
                for bad in mutations {
                    assert!(NamedFunctionText::from_bootstrap_borrowed(
                        bad,
                        &signature,
                        forward.call.clone()
                    )
                    .is_err());
                }
            }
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
