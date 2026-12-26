//! Reconstruct the comparison body for the shipped File descriptor slot.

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
fn render(source: &str) -> Result<String> {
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
    let release = format!("resource::release(self, |{descriptor}| unsafe {{ syscalls::close({descriptor}) }})");
    let tokens = |text: &str| text.parse::<TokenStream>().map(|tokens| tokens.to_string())
        .map_err(|_| invalid("invalid named File cleanup tokens"));
    let canonical = tokens(&format!("{{ let _ = {release}; }}"))?;
    let authored = tokens(source)?;
    if authored != canonical && authored != tokens(&format!("{{ {release}; }}"))? {
        return Err(invalid("named File cleanup differs from the exact release call"));
    }
    Ok(canonical)
}

impl NamedFunctionText {
    /// Retain canonical text and the one close requirement for the shipped fd slot.
    pub fn from_file_release(
        source: &str, signature: &FunctionSignature, operation: &FileRelease,
    ) -> Result<Option<Self>> {
        if operation.field != "fd" || record_pin(signature) != Some(operation.record_impl_hash.as_str()) {
            return Ok(None);
        }
        let text = Self {
            version: TEXT_VERSION,
            text: render(source)?,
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
        if !self.package_references.iter().any(|reference| reference.qualified_interface == "syscalls.close") {
            return Ok(None);
        }
        let [close] = self.package_references.as_slice() else {
            return Err(invalid("named File cleanup requires exactly one close reference"));
        };
        if self.version != TEXT_VERSION || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some() || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some() || !self.scalar_references.is_empty()
            || self.record_field_type.is_some() || self.record_constructor_type_hash.is_some()
            || render(&self.text)? != self.text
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
        let record = record_pin(&signature).ok_or_else(|| invalid("named File cleanup requires the exact exclusive receiver"))?;
        FileRelease { record_impl_hash: record.into(), field: "fd".into(), close: close.clone() }
            .canonical_body().map(Some)
    }
}
