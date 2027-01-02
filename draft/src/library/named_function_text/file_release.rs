//! Reconstruct the checked release of a descriptor stored in a declared resource slot.

use crate::canonical_ast::scoped_syscall::DescriptorUse;
use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::file_release::FileRelease,
    structure::{receiver_type, ReceiverMode},
    CallableKind, FunctionSignature, Manifest, Result, invalid,
};
use proc_macro2::TokenStream;
use serde_json::Value;
use syn::{Block, Expr, ExprCall, Ident, Pat, Stmt};

/// Read the exclusive receiver of the synchronous Unit cleanup.
fn record_pin(signature: &FunctionSignature) -> Option<&str> {
    let typed = &signature.typed;
    let [receiver] = typed["parameters"].as_array()?.as_slice() else { return None };
    let (record, ReceiverMode::Exclusive) = receiver_type(&receiver["type"])? else { return None };
    (signature.callable_kind() == CallableKind::Synchronous && typed["result"] == "Unit"
        && receiver["name"] == "self" && typed.get("type_parameters").is_none()
        && matches!(typed["safety"].as_str(), None | Some("safe"))).then_some(record)
}

/// Normalize the exact cleanup form while retaining its bound descriptor spelling.
fn render(source: &str, reference: &crate::canonical_ast::PackageCall) -> Result<String> {
    let block: Block = syn::parse_str(source).map_err(|_| invalid("invalid named File cleanup text"))?;
    let call = match block.stmts.as_slice() {
        [Stmt::Expr(Expr::Call(call), Some(_))] => Some(call),
        [Stmt::Local(local)] if matches!(local.pat, Pat::Wild(_)) => local.init.as_ref().and_then(|init| {
            if let Expr::Call(call) = init.expr.as_ref() { Some(call) } else { None }
        }),
        _ => None,
    };
    let Some(ExprCall { args, .. }) = call else { return Err(invalid("missing named File release call")) };
    let Some(Expr::Closure(closure)) = args.get(1) else { return Err(invalid("missing named File release callback")) };
    let Some(Pat::Ident(descriptor)) = closure.inputs.first() else {
        return Err(invalid("missing named File release descriptor"));
    };
    let descriptor: &Ident = &descriptor.ident;
    let close = crate::linux_review::interface(DescriptorUse::RELEASE.call_role(reference)?)?.replace('.', "::");
    let release = format!("resource::release(self, |{descriptor}| unsafe {{ {close}({descriptor}) }})");
    let tokens = |text: &str| text.parse::<TokenStream>().map(|tokens| tokens.to_string())
        .map_err(|_| invalid("invalid named File cleanup tokens"));
    let canonical = tokens(&format!("{{ let _ = {release}; }}"))?;
    let authored = tokens(source)?;
    if authored != canonical && authored != tokens(&format!("{{ {release}; }}"))? {
        return Err(invalid("named File cleanup differs from the exact release call"));
    }
    Ok(canonical)
}

// The source-level release takes an owner, so the slot never appears in
// its operands. Persist it in canonical text for independent AST replay.
// Existing unannotated records encode the original slot, preserving their bytes.
const FIELD_PREFIX: &str = "// resource.field = ";
pub(super) const LEGACY_FIELD: &str = "fd";

pub(super) fn with_field(field: &str, body: &str) -> Result<String> {
    if !crate::structure::identifier(field) {
        return Err(invalid("invalid descriptor slot"));
    }
    Ok(if field == LEGACY_FIELD {
        body.into()
    } else {
        format!("{FIELD_PREFIX}{field}\n{body}")
    })
}

pub(super) fn split_field(source: &str) -> Result<(Option<&str>, &str)> {
    let Some(rest) = source.trim_start().strip_prefix(FIELD_PREFIX) else { return Ok((None, source)) };
    let (field, body) = rest.split_once('\n').ok_or_else(|| invalid("missing descriptor operation body"))?;
    if !crate::structure::identifier(field) || field == LEGACY_FIELD || body.contains(FIELD_PREFIX) {
        return Err(invalid("noncanonical descriptor slot"));
    }
    Ok((Some(field), body))
}

impl NamedFunctionText {
    /// Retain the descriptor slot from the declaration, independent of callback parameter names.
    pub fn from_file_release(
        source: &str, signature: &FunctionSignature, operation: &FileRelease,
    ) -> Result<Option<Self>> {
        if record_pin(signature) != Some(operation.record_impl_hash.as_str()) {
            return Ok(None);
        }
        let (stored, source) = split_field(source)?;
        if stored.is_some_and(|field| field != operation.field) {
            return Err(invalid(
                "named descriptor slot differs from the declared resource",
            ));
        }
        let body = render(source, &operation.close)?;
        let text = Self {
            version: TEXT_VERSION,
            text: with_field(&operation.field, &body)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![operation.close.clone()],
            scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        if text.file_release_body()? != Some(operation.canonical_body()?) {
            return Err(invalid("named File cleanup differs from its exact operation"));
        }
        Ok(Some(text))
    }

    /// Restore the closed File body from canonical text, exact prototype and close requirement.
    pub(super) fn file_release_body(&self) -> Result<Option<Value>> {
        if !self.resource_candidate(DescriptorUse::RELEASE, "resource::release") {
            return Ok(None);
        }
        let [close] = self.package_references.as_slice() else {
            return Err(invalid("named File cleanup requires exactly one close reference"));
        };
        let (field, body) = split_field(&self.text)?;
        if self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || !self.scalar_references.is_empty()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
            || render(body, close)? != body
            || with_field(field.unwrap_or(LEGACY_FIELD), body)? != self.text
        {
            return Err(invalid("invalid named File cleanup envelope"));
        }
        let prototype = self.scalar_signature.as_deref()
            .ok_or_else(|| invalid("missing named File cleanup signature"))?;
        let manifest = Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let signature = crate::parse_function_signature(&manifest, prototype)?;
        let record = record_pin(&signature)
            .ok_or_else(|| invalid("named File cleanup requires the exact exclusive receiver"))?;
        FileRelease {
            record_impl_hash: record.into(),
            field: field.unwrap_or(LEGACY_FIELD).into(),
            close: close.clone(),
        }
        .canonical_body()
        .map(Some)
    }
}
