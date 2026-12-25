//! Recover a hosted stdio entry from its named text and exact requirements.

use super::{NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{stdio_entry, PackageCall},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;

impl NamedFunctionText {
    pub fn from_numeric(
        source: &str,
        helper: &str,
        calls: Vec<PackageCall>,
    ) -> Result<(Self, Value)> {
        let [stdout, write, extra @ ..] = calls.as_slice() else {
            return Err(invalid("missing numeric providers"));
        };
        let profile = stdio_entry::Numeric {
            helper: helper.into(),
            extra: extra.to_vec(),
        };
        let text = profile.text(source)?;
        let signature = profile.prototype();
        let entry = stdio_entry::StdioEntry {
            stdout: stdout.clone(),
            write: write.clone(),
            join: None,
            numeric: Some(profile),
            bytes: vec![],
        };
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: calls,
                scalar_signature: Some(signature.into()),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            entry.canonical_body()?,
        ))
    }

    pub fn from_echo(
        source: &str,
        [stdout, write, join]: [PackageCall; 3],
    ) -> Result<(Self, Value)> {
        use quote::ToTokens;
        let canonical = |s: &str| {
            syn::parse_str::<syn::Block>(s)
                .map(|b| b.to_token_stream().to_string())
                .map_err(|_| invalid("invalid echo entry"))
        };
        let text = canonical(source)?;
        if text != canonical(&crate::canonical_ast::byte_output::template("echo")?)? {
            return Err(invalid("changed reserved echo body"));
        }
        let entry = stdio_entry::StdioEntry {
            stdout: stdout.clone(),
            write: write.clone(),
            join: Some(join.clone()),
            numeric: None,
            bytes: vec![10],
        };
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: vec![stdout, write, join],
                scalar_signature: Some(entry.prototype().into()),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            entry.canonical_body()?,
        ))
    }

    /// Preserve the authored File local, exact byte literal and interface requirements.
    pub fn from_stdio_entry(
        source: &str,
        signature: &FunctionSignature,
        references: [PackageCall; 2],
    ) -> Result<(Self, Value)> {
        let prototype = crate::function_signature_text(&signature.typed)?;
        if prototype != "() -> ExitStatus" {
            return Err(invalid(
                "hosted stdio entry requires its exact ExitStatus signature",
            ));
        }
        let (text, operation) = stdio_entry::project_source(source, references.clone())?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: Vec::from(references),
                scalar_signature: Some(prototype),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            operation.canonical_body()?,
        ))
    }

    /// Preserve the authored raw write operands and the selected interface.
    pub fn from_write_loop(
        source: &str,
        signature: &FunctionSignature,
        write: PackageCall,
    ) -> Result<(Self, Value)> {
        let prototype = crate::function_signature_text(&signature.typed)?;
        if prototype != "() -> ExitStatus" {
            return Err(invalid(
                "hosted stdio entry requires its exact ExitStatus signature",
            ));
        }
        let (text, operation) =
            crate::canonical_ast::write_loop::WriteLoop::project(source, write.clone())?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: vec![write],
                scalar_signature: Some(prototype),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            operation,
        ))
    }

    /// Recheck source and ordered references before deriving the canonical entry.
    pub(super) fn stdio_entry_body(&self) -> Result<Option<Value>> {
        if let Some(call) = self
            .package_references
            .iter()
            .find(|call| matches!(call.package_slot.as_str(), "calculator_ops" | "balance_ops"))
        {
            let (named, body) = Self::from_numeric(
                &self.text,
                &call.package_slot,
                self.package_references.clone(),
            )?;
            if named != *self {
                return Err(invalid("changed numeric entry metadata"));
            }
            return Ok(Some(body));
        }
        if self.scalar_signature.as_deref() == Some("(args: LaunchArgs) -> ExitStatus")
            && self
                .package_references
                .iter()
                .any(|call| call.qualified_interface == "stdlib.join")
        {
            let calls = self
                .package_references
                .clone()
                .try_into()
                .map_err(|_| invalid("expected stdout, write_all and join"))?;
            let (named, body) = Self::from_echo(&self.text, calls)?;
            if named != *self {
                return Err(invalid("changed named echo entry"));
            }
            return Ok(Some(body));
        }
        let raw = matches!(self.package_references.as_slice(), [call] if call.qualified_interface == "syscalls.write")
            && self.text.contains("while");
        if self.scalar_signature.as_deref() != Some("() -> ExitStatus")
            || (!raw && (!self.text.contains("stdout") || !self.text.contains("write_all")))
        {
            return Ok(None);
        }
        if self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || !self.scalar_references.is_empty()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid("invalid named hosted stdio entry envelope"));
        }
        if raw {
            let [write] = self.package_references.as_slice() else {
                return Err(invalid("expected one raw write reference"));
            };
            let (canonical, body) =
                crate::canonical_ast::write_loop::WriteLoop::project(&self.text, write.clone())?;
            if canonical != self.text {
                return Err(invalid("noncanonical write loop text"));
            }
            return Ok(Some(body));
        }
        let [stdout, write] = self.package_references.as_slice() else {
            return Err(invalid(
                "hosted stdio entry requires ordered stdout and write_all pins",
            ));
        };
        let (canonical, entry) =
            stdio_entry::project_source(&self.text, [stdout.clone(), write.clone()])?;
        if canonical != self.text {
            return Err(invalid("noncanonical named hosted stdio entry"));
        }
        entry.canonical_body().map(Some)
    }
}
