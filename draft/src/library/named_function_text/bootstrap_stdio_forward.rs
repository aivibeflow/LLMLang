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

impl NamedFunctionText {
    pub fn from_bootstrap_stdio_forward(
        source: &str,
        signature: &FunctionSignature,
        call: PackageCall,
    ) -> Result<(Self, Value)> {
        let [operation] = Operation::candidates(&signature.typed) else {
            return Err(invalid("comparison requires a borrowed stdio prototype"));
        };
        let forward = Forward::project(source, signature, call, *operation)?;
        Ok((
            Self::forward_text(&forward, signature)?,
            forward.canonical_body()?,
        ))
    }

    fn forward_text(forward: &Forward, signature: &FunctionSignature) -> Result<Self> {
        Ok(Self {
            version: TEXT_VERSION,
            text: forward
                .operation
                .source(&signature.typed, &forward.call.qualified_interface, false)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![forward.call.clone()],
            scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        })
    }

    /// The authoring server resolves the operation from the selected provider.
    /// Keep the v1 wire spelling for both implicit and explicit returns.
    pub fn from_stdio_forward(
        operation: Operation,
        source: &str,
        signature: &FunctionSignature,
        call: PackageCall,
    ) -> Result<(Self, Value)> {
        let stored = operation.source(&signature.typed, &call.qualified_interface, true)?;
        let source: syn::Block =
            syn::parse_str(source).map_err(|_| invalid("invalid stdio forwarding source"))?;
        let source = source.to_token_stream().to_string();
        let normalized = if source == stored {
            operation.source(&signature.typed, &call.qualified_interface, false)?
        } else {
            source
        };
        let forward = Forward::project(&normalized, signature, call, operation)?;
        let mut named = Self::forward_text(&forward, signature)?;
        if operation.acquisition_descriptor().is_none() {
            named.text = stored;
        }
        Ok((named, forward.ordinary_body()?))
    }

    pub(super) fn bootstrap_stdio_forward_body(&self, body_hash: Option<&str>) -> Result<Option<Value>> {
        let [call] = self.package_references.as_slice() else {
            return Ok(None);
        };
        let Some(prototype) = self.scalar_signature.as_deref()
            .filter(|text| text.starts_with("safe ") && text.contains(" -> {\"result\":["))
        else {
            return Ok(None);
        };
        let signature = crate::parse_function_signature(
            &crate::canonical_ast::file_acquisition::manifest(),
            prototype,
        )?;
        for &operation in Operation::candidates(&signature.typed) {
            let source = operation.source(&signature.typed, &call.qualified_interface, false)?;
            let borrowed = operation.acquisition_descriptor().is_none();
            let explicit = borrowed && self.text == operation.source(&signature.typed, &call.qualified_interface, true)?;
            if !explicit && self.text != source {
                continue;
            }
            if self.version != TEXT_VERSION
                || self.primitive_reference.is_some()
                || self.adapter_reference.is_some()
                || self.vector_clone_trap.is_some()
                || !self.scalar_references.is_empty()
                || self.record_field_type.is_some()
                || self.record_constructor_type_hash.is_some()
            {
                return Err(invalid("invalid named stdio forward envelope"));
            }
            let forward = Forward::project(&source, &signature, call.clone(), operation)?;
            if borrowed && !explicit {
                return forward.canonical_body().map(Some);
            }
            let body = forward.ordinary_body()?;
            // v1 has the same type and wire syntax for both descriptor acquisitions.
            // Recover only the retained canonical kind. Server replay independently
            // checks the descriptor against the selected provider implementation.
            if borrowed || Some(crate::semantic_identity::body_hash(&body)?.as_str()) == body_hash {
                return Ok(Some(body));
            }
        }
        Ok(None)
    }
}

#[test]
fn active_bootstrap_stdio_named_comparison_preserves_selected_result_and_operands() -> Result<()> {
    use crate::{canonical_ast::bootstrap_stdio_forward::stdio_contract, semantic_identity, Package};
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
            stdio_contract()
        };
        let mut forward = Forward {
            read_rule: None,
            operation,
            file: "12".repeat(32),
            transfer_error: (operation == Operation::WriteAll).then(|| "34".repeat(32)),
            call: PackageCall {
                package_slot: "device.console".into(),
                qualified_interface: format!("device.console.{}", operation.fixture_interface()),
                function_signature_hash: String::new(),
                required_interface_hash: String::new(),
                required_contract_hash: required.into(),
            },
        };
        let prototype = forward.typed_signature(Some(&"ab".repeat(32)), Some(&"cd".repeat(32)))?;
        let signature = crate::parse_function_signature(&manifest, &prototype)?;
        forward.call.function_signature_hash =
            package.stage_function_signature(&signature.typed)?;
        forward.call.required_interface_hash = semantic_identity::interface_hash(
            &forward.call.qualified_interface,
            required,
            &forward.call.function_signature_hash,
        )?;
        let mut stale = signature.typed.clone();
        if operation == Operation::WriteAll {
            stale["result"]["result"][1]["struct_impl_hash"] = json!("ef".repeat(32));
        } else {
            stale["result"]["result"][1]["constant_hash"] = json!("ef".repeat(32));
        }
        assert!(forward.check_prototype(&stale).is_err());
        let ast = forward.canonical_body()?;
        assert_eq!(Forward::from_body(&ast)?, forward);
        if let Some(descriptor) = operation.acquisition_descriptor() {
            assert_eq!(ast["body"]["standard_descriptor"], descriptor);
            let mut renamed = forward.clone();
            renamed.call.qualified_interface = "device.console.acquire".into();
            renamed.call.required_interface_hash = semantic_identity::interface_hash(
                &renamed.call.qualified_interface, required, &renamed.call.function_signature_hash,
            )?;
            let comparison = renamed.canonical_body()?;
            assert_eq!(Forward::from_body(&comparison)?, renamed);
            assert!(renamed.ordinary_body()?["body"].get("standard_descriptor").is_none());
            for wrong in [Value::Null, json!(-1), json!(2), json!("0")] {
                let mut invalid = comparison.clone();
                invalid["body"]["standard_descriptor"] = wrong;
                assert!(Forward::from_body(&invalid).is_err());
            }
        }
        let comparison_row = semantic_identity::SemanticFunction::new(
            &forward.call.function_signature_hash,
            ast.clone(),
            stdio_contract(),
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
            let (ordinary, lowered) = NamedFunctionText::from_stdio_forward(operation,
                &operation.source(&signature.typed, &forward.call.qualified_interface, false)?,
                &signature,
                forward.call.clone(),
            )?;
            let (explicit, explicit_ast) = NamedFunctionText::from_stdio_forward(operation,
                &operation.source(&signature.typed, &forward.call.qualified_interface, true)?,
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
            assert_eq!(ordinary.project_bound(stdio_contract(), &semantic_identity::body_hash(&lowered)?)?, lowered);
            assert!(NamedFunctionText::from_bootstrap_stdio_forward(
                &operation.source(&signature.typed, &forward.call.qualified_interface, false)?,
                &signature,
                forward.call.clone(),
            )
            .is_err());
            let make_row = |named, body| -> Result<_> {
                let row = semantic_identity::SemanticFunction::from_projection(
                    &forward.call.function_signature_hash,
                    body,
                    stdio_contract(),
                    "x86_64",
                    "linux",
                    Some(named),
                )?;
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
            assert!(NamedFunctionText::from_stdio_forward(Operation::Stdout,
                &operation.source(&signature.typed, &forward.call.qualified_interface, false)?,
                &signature,
                forward.call.clone(),
            )
            .is_err());
            let (text, comparison) = NamedFunctionText::from_bootstrap_stdio_forward(
                &operation.source(&signature.typed, &forward.call.qualified_interface, false)?,
                &signature,
                forward.call.clone(),
            )?;
            assert_eq!(comparison, ast);
            assert_eq!(text.project(stdio_contract())?, ast);
            if operation.acquisition_descriptor().is_none() {
                let stored = operation.source(&signature.typed, &forward.call.qualified_interface, true)?;
                let (tail, typed) = NamedFunctionText::from_stdio_forward(operation,
                    &operation.source(&signature.typed, &forward.call.qualified_interface, false)?,
                    &signature,
                    forward.call.clone(),
                )?;
                let (explicit, explicit_ast) = NamedFunctionText::from_stdio_forward(operation,
                    &stored,
                    &signature,
                    forward.call.clone(),
                )?;
                assert_eq!(explicit.project(stdio_contract())?, explicit_ast);
                assert_eq!(tail.project(stdio_contract())?, typed);
                assert_eq!(tail.text, explicit.text);
                assert_eq!(typed, explicit_ast);
                assert_ne!(typed, ast);
                assert_ne!(tail.text, text.text);
                let mutations = match operation {
                    Operation::Read => [
                        "{ device::console::io::read(dst, file) }",
                        "{ device::console::io::read(file, &mut dst[1..]) }",
                        "{ Ok(device::console::io::read(file, dst)?) }",
                    ],
                    Operation::WriteAll => [
                        "{ device::console::io::write_all(src, file) }",
                        "{ device::console::io::write_all(file, &src[1..]) }",
                        "{ Ok(device::console::io::write_all(file, src)?) }",
                    ],
                    _ => unreachable!("only borrowed operands"),
                };
                for bad in mutations {
                    assert!(NamedFunctionText::from_stdio_forward(operation,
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
            "{ device::console::io::read(dst, file) }",
            &signature,
            forward.call.clone()
        )
        .is_err());
        let mut changed = ast.clone();
        changed["body"]["return"] = json!("replace_error_channel");
        assert!(Forward::from_body(&changed).is_err());
        let mut changed = text.clone();
        changed.package_references[0].required_contract_hash = "56".repeat(32);
        assert!(changed.project(stdio_contract()).is_err());
    }
    Ok(())
}

#[test]
fn borrowed_tails_bind_operands_and_replay_the_exact_prefix() -> Result<()> {
    use crate::{Package, semantic_identity, canonical_ast::bootstrap_stdio_forward::stdio_contract};
    let manifest = crate::canonical_ast::file_acquisition::manifest();
    let mut package = Package::empty(manifest.clone()).as_unified_profile()?;
    for operation in [Operation::Read, Operation::WriteAll] {
        let rule = "read_writes_prefix(payload)";
        let required = if operation == Operation::Read {
            semantic_identity::ensures_contract(rule)
        } else {
            stdio_contract().into()
        };
        let file = "12".repeat(32);
        let error = "34".repeat(32);
        let (slice, result) = if operation == Operation::Read {
            ("&mut [U8]", serde_json::json!([{"constant_hash":"ab".repeat(32)}, {"constant_hash":error}]))
        } else {
            ("&[U8]", serde_json::json!(["Unit", {"struct_impl_hash":error}]))
        };
        let signature = crate::function_signature_text(&serde_json::json!({
            "safety":"safe", "parameters":[
                {"name":"stream","type":{"borrow":"exclusive","type":{"struct_impl_hash":file}}},
                {"name":"payload","type":slice}
            ], "result":{"result":result}
        }))?;
        let signature = crate::parse_function_signature(&manifest, &signature)?;
        let pin = package.stage_function_signature(&signature.typed)?;
        let name = "devices.move_bytes";
        let call = PackageCall {
            package_slot: "devices".into(),
            qualified_interface: name.into(),
            required_interface_hash: semantic_identity::interface_hash(name, &required, &pin)?,
            function_signature_hash: pin,
            required_contract_hash: required,
        };
        let project = |source: &str| NamedFunctionText::from_stdio_forward(operation, source, &signature, call.clone());
        let (named, body) = project("{ devices::move_bytes(stream, payload) }")?;
        assert_eq!(named.project(stdio_contract())?, body);
        assert_eq!(project("{ return devices::move_bytes(stream, payload); }")?.1, body);
        for bad in ["payload, stream", "stream, stream", "file, dst", "stream, &mut payload[1..]"] {
            assert!(project(&format!("{{ devices::move_bytes({bad}) }}")).is_err());
        }
        let mut stale = body.clone();
        stale["body"]["read_rule"] = serde_json::json!("read_writes_prefix(stream)");
        assert!(Forward::from_body(&stale).is_err());
        if operation == Operation::Read {
            assert_eq!(body["body"]["read_rule"], rule);
            stale["body"].as_object_mut().unwrap().remove("read_rule");
            assert!(Forward::from_body(&stale).is_err());
            let mut other = signature.typed.clone();
            other["parameters"][1]["name"] = serde_json::json!("bytes");
            assert!(Forward::from_body(&body)?.check_concrete(&other).is_err());
        }
    }
    Ok(())
}
