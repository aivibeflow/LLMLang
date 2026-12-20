//! Restore closed ordinary Linux syscall wrappers from exact named text.

use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{
        file_acquisition, scoped_syscall, syscall_adapter::SyscallTail, AstEnvelope, PackageCall,
    },
    function_signature_text, invalid,
    primitive::SYSCALL_I64_SIGNATURE,
    semantic_identity::{interface_hash, SemanticFunction},
    FunctionSignature, Result,
};

impl NamedFunctionText {
    /// Render the exact returning syscall and restore its ordinary ABI operands.
    pub fn from_ordinary_scoped_syscall(
        tail: &SyscallTail,
        signature: &FunctionSignature,
        reference: PackageCall,
    ) -> Result<(Self, AstEnvelope)> {
        let body = project(tail, signature, &reference)?;
        let text = Self {
            version: TEXT_VERSION,
            text: render(tail),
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
    pub fn is_ordinary_scoped_syscall(&self) -> bool {
        self.adapter_reference.is_some() && self.scalar_signature.is_some()
    }
}

/// Rebuild the existing seven-word ordinary call without resolving a live provider.
fn project(
    tail: &SyscallTail,
    signature: &FunctionSignature,
    reference: &PackageCall,
) -> Result<AstEnvelope> {
    if tail.main != "builtin::syscall" || tail.fallback.is_some() {
        return Err(invalid(
            "named ordinary syscall requires the exact returning builtin tail",
        ));
    }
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
            "named syscall requires the exact builtin.syscall reference",
        ));
    }
    crate::resolve_function_signature(
        &file_acquisition::manifest(),
        &reference.function_signature_hash,
        SYSCALL_I64_SIGNATURE,
    )?;
    let operands = scoped_syscall::project_operands(tail, signature)?;
    scoped_syscall::ordinary_body(signature, reference, &operands)
}

fn render(tail: &SyscallTail) -> String {
    let arguments = tail
        .args
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    format!("{{ builtin::syscall({}, {arguments}) }}", tail.number)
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
        return Err(invalid("invalid named ordinary syscall metadata"));
    }
    let prototype = text
        .scalar_signature
        .as_deref()
        .ok_or_else(|| invalid("missing named syscall prototype"))?;
    let signature = crate::parse_function_signature(&file_acquisition::manifest(), prototype)?;
    let reference = text
        .adapter_reference
        .as_ref()
        .ok_or_else(|| invalid("missing named syscall reference"))?;
    let tail = syn::parse_str::<SyscallTail>(&text.text)
        .map_err(|error| invalid(format!("invalid named ordinary syscall: {error}")))?;
    let body = project(&tail, &signature, reference)?;
    if render(&tail) != text.text {
        return Err(invalid("noncanonical named ordinary syscall"));
    }
    Ok(body)
}

/// Require the ordinary wrapper's exact target columns and caller signature hash.
pub(crate) fn check_function_scope(function: &SemanticFunction) -> Result<()> {
    let Some(named) = function
        .named_text
        .as_ref()
        .filter(|text| text.is_ordinary_scoped_syscall())
    else {
        return Ok(());
    };
    if (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux") {
        return Err(invalid(
            "named ordinary syscall requires Linux x86-64 scope",
        ));
    }
    let prototype = named
        .scalar_signature
        .as_deref()
        .ok_or_else(|| invalid("missing named syscall prototype"))?;
    crate::resolve_function_signature(
        &file_acquisition::manifest(),
        &function.function_signature_hash,
        prototype,
    )?;
    Ok(())
}
