//! Restore the ordinary Linux read/write wrapper from exact named text.

use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{
        dependent_call, file_acquisition, syscall_adapter::SyscallTail, AbiOperand, AstEnvelope,
        BodyType, BorrowRole, Expression, PackageCall, PackageCallSignature, ScalarBody,
        ScalarType, Statement, AST_ENCODING_VERSION,
    },
    function_signature_text, invalid,
    primitive::SYSCALL_I64_SIGNATURE,
    semantic_identity::{interface_hash, SemanticFunction},
    FunctionSignature, Result,
};

impl NamedFunctionText {
    /// Render the exact returning read/write call and restore its ordinary ABI operands.
    pub fn from_ordinary_byte_transfer(
        tail: &SyscallTail,
        signature: &FunctionSignature,
        reference: PackageCall,
    ) -> Result<(Self, AstEnvelope)> {
        let body = project(tail, signature, &reference)?;
        let text = Self {
            version: TEXT_VERSION,
            text: tail.render_byte_transfer()?,
            primitive_reference: None,
            adapter_reference: Some(reference),
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(function_signature_text(&signature.typed)?),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        Ok((text, body))
    }

    /// Recognize the prototype-bearing ordinary form. The comparison form
    /// stores the adapter reference without an exact caller prototype.
    pub fn is_ordinary_byte_transfer(&self) -> bool {
        self.adapter_reference.is_some() && self.scalar_signature.is_some()
    }
}

/// Rebuild the existing seven-word ordinary call without resolving a live provider.
fn project(
    tail: &SyscallTail,
    signature: &FunctionSignature,
    reference: &PackageCall,
) -> Result<AstEnvelope> {
    tail.check_byte_transfer_signature(&signature.typed)?;
    reference.validate()?;
    if reference.package_slot != "builtin"
        || reference.qualified_interface != "builtin.syscall"
        || reference.required_interface_hash
            != interface_hash(
                &reference.qualified_interface,
                &reference.required_contract_hash,
                &reference.function_signature_hash,
            )?
    {
        return Err(invalid(
            "named byte transfer requires the exact builtin.syscall reference",
        ));
    }
    crate::resolve_function_signature(
        &file_acquisition::manifest(),
        &reference.function_signature_hash,
        SYSCALL_I64_SIGNATURE,
    )?;
    let prototype = dependent_call::scoped_abi_prototype(signature)?
        .ok_or_else(|| invalid("missing named byte-transfer prototype"))?;
    let role = if tail.number == 0 {
        BorrowRole::Exclusive
    } else {
        BorrowRole::Shared
    };
    let word = |value: u16| Expression::Integer {
        ty: ScalarType::Usize,
        value: value.to_string(),
    };
    let body = AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters: prototype.parameters,
            result: BodyType::Scalar(prototype.result),
            statements: vec![Statement::Return {
                value: Expression::PackageCall {
                    reference: reference.clone(),
                    signature: PackageCallSignature::ScopedAbi {
                        abi_operands: [
                            AbiOperand::Word,
                            AbiOperand::ZeroExtendU32,
                            AbiOperand::BufferAddress {
                                extent_operand: 3,
                                role,
                            },
                            AbiOperand::Word,
                            AbiOperand::Word,
                            AbiOperand::Word,
                            AbiOperand::Word,
                        ],
                        result: prototype.result,
                    },
                    arguments: vec![
                        word(tail.number),
                        Expression::Binding { id: 0 },
                        Expression::Binding { id: 1 },
                        Expression::Binding { id: 2 },
                        word(0),
                        word(0),
                        word(0),
                    ],
                },
            }],
        },
    };
    body.validate()?;
    Ok(body)
}

/// Recover the named body from its exact caller prototype and package reference.
pub(super) fn wire_body(text: &NamedFunctionText) -> Result<AstEnvelope> {
    if text.version != TEXT_VERSION
        || text.text.len() > crate::MAX_RECORD
        || text.primitive_reference.is_some()
        || text.vector_clone_trap.is_some()
        || !text.package_references.is_empty()
        || !text.scalar_references.is_empty()
        || text.record_field_type.is_some()
        || text.record_constructor_type_hash.is_some()
    {
        return Err(invalid("invalid named ordinary byte-transfer metadata"));
    }
    let prototype = text
        .scalar_signature
        .as_deref()
        .ok_or_else(|| invalid("missing named byte-transfer prototype"))?;
    let signature = crate::parse_function_signature(&file_acquisition::manifest(), prototype)?;
    let reference = text
        .adapter_reference
        .as_ref()
        .ok_or_else(|| invalid("missing named byte-transfer reference"))?;
    let tail = syn::parse_str::<SyscallTail>(&text.text)
        .map_err(|error| invalid(format!("invalid named ordinary byte transfer: {error}")))?;
    if tail.render_byte_transfer()? != text.text {
        return Err(invalid("noncanonical named ordinary byte transfer"));
    }
    project(&tail, &signature, reference)
}

/// Require the ordinary wrapper's exact target columns and caller signature hash.
pub(crate) fn check_function_scope(function: &SemanticFunction) -> Result<()> {
    let Some(named) = function
        .named_text
        .as_ref()
        .filter(|text| text.is_ordinary_byte_transfer())
    else {
        return Ok(());
    };
    if (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux") {
        return Err(invalid(
            "named ordinary byte transfer requires Linux x86-64 scope",
        ));
    }
    let prototype = named
        .scalar_signature
        .as_deref()
        .ok_or_else(|| invalid("missing named byte-transfer prototype"))?;
    crate::resolve_function_signature(
        &file_acquisition::manifest(),
        &function.function_signature_hash,
        prototype,
    )?;
    Ok(())
}
