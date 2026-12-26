//! Typed replay for shared byte inputs or an exclusive byte output.
use super::{compound, NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{canonical_ast::byte_program, invalid, FunctionSignature, Result};
use serde_json::Value;
use syn::Ident;

fn names(text: &str) -> Option<(Ident, Ident, bool)> {
    let (input, rest) = text.strip_prefix('(')?.split_once(": ByteSlice, ")?;
    let (output, writable) = match rest.strip_suffix(": \"&mut [U8]\") -> Bool") {
        Some(output) => (output, true),
        None => (rest.strip_suffix(": ByteSlice) -> Bool")?, false),
    };
    Some((
        syn::parse_str(input).ok()?,
        syn::parse_str(output).ok()?,
        writable,
    ))
}

pub fn parameters(signature: &FunctionSignature) -> Option<(Ident, Ident, bool)> {
    names(&crate::function_signature_text(&signature.typed).ok()?)
}

pub fn inputs(text: &str, refs: usize) -> Option<(Ident, Ident, bool)> {
    match refs {
        0 => names(text),
        3 => {
            let [a, b] = super::vector_concat::parameters(text)?;
            Some((a, b, false))
        }
        _ => None,
    }
}

use byte_program::records;

impl NamedFunctionText {
    pub fn from_byte_record(
        package: &crate::Package,
        signature: &FunctionSignature,
        source: &str,
        refs: Vec<crate::canonical_ast::PackageCall>,
    ) -> Result<(Self, Value)> {
        let block = compound::parse(source)?;
        let prototype = crate::function_signature_text(&signature.typed)?;
        let ast = records::project(&block, &prototype, &refs, &|r| {
            records::declaration(package, r)
        })?;
        let named = Self {
            version: TEXT_VERSION,
            text: compound::render(&block)?,
            scalar_signature: Some(prototype),
            scalar_references: records::references(&ast)?,
            package_references: refs,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        if named.byte_program_body()? != ast {
            return Err(invalid("named byte record changed typed meaning"));
        }
        Ok((named, ast))
    }

    fn is_record(&self) -> bool {
        self.scalar_signature.as_deref().is_some_and(|text| {
            // Byte record prototypes overlap the earlier renderer and scan
            // grammars. Preserve their wire identity when the typed scan
            // actually projects, or the ordered renderer links identify it.
            if self.counted_renderer_signature().is_some() || self.is_reserved_renderer() {
                return false;
            }
            if self.package_references.is_empty() && self.scalar_references.is_empty()
                && self.is_framing_scan()
                && super::context::Context::parse(text).is_ok_and(|context| {
                    context.is_some_and(|ctx| compound::parse(&self.text)
                        .is_ok_and(|block| ctx.body(&block).is_ok()))
                })
            {
                return false;
            }
            if records::prototype(text).is_err() {
                return false;
            }
            if matches!(
                self.scalar_references.first(),
                Some(ScalarReference::RecordDirect { .. })
            ) {
                return true;
            }
            if !self.scalar_references.is_empty() {
                return false;
            }
            if let Some((input, output, writable)) = inputs(text, self.package_references.len()) {
                // Keep the original portable transform identity whenever its
                // narrower grammar can represent the same named program.
                return writable
                    && compound::parse(&self.text).is_ok_and(|block| {
                        byte_program::project(&block, &input, &output, true).is_err()
                            && self.replay_record().is_ok()
                    });
            }
            if !self.package_references.is_empty() {
                return self.package_references[0].qualified_interface == "stdlib.to_vec"
                    && !self.vector_concat().is_ok_and(|body| body.is_some());
            }
            self.replay_record().is_ok()
        })
    }

    fn replay_record(&self) -> Result<Value> {
        let syntax = compound::parse(&self.text)?;
        compound::check_canonical(&syntax, &self.text)?;
        let ast = records::project(
            &syntax,
            self.scalar_signature
                .as_deref()
                .ok_or_else(|| invalid("missing prototype"))?,
            &self.package_references,
            &|call| {
                self.scalar_references
                    .iter()
                    .find_map(|r| match r {
                        ScalarReference::RecordDirect {
                            reference,
                            signature,
                        } if reference == call => Some(signature.clone()),
                        _ => None,
                    })
                    .ok_or_else(|| invalid("missing checked byte record reference"))
            },
        )?;
        if records::references(&ast)? != self.scalar_references {
            return Err(invalid("inconsistent byte record references"));
        }
        Ok(ast)
    }
    pub(crate) fn is_byte_program(&self) -> bool {
        self.is_record()
            || self
                .scalar_signature
                .as_deref()
                .and_then(|s| inputs(s, self.package_references.len()))
                .is_some()
    }

    pub fn from_byte_program(signature: &FunctionSignature, source: &str) -> Result<(Self, Value)> {
        Self::from_byte_program_refs(signature, source, vec![])
    }

    pub fn from_byte_program_refs(
        signature: &FunctionSignature,
        source: &str,
        refs: Vec<crate::canonical_ast::PackageCall>,
    ) -> Result<(Self, Value)> {
        let (input, output, writable) = inputs(
            &crate::function_signature_text(&signature.typed)?,
            refs.len(),
        )
        .ok_or_else(|| invalid("expected byte program parameters"))?;
        let syntax = compound::parse(source)?;
        let projected = byte_program::project_with_refs(&syntax, &input, &output, writable, &refs)?;
        let named = Self {
            version: TEXT_VERSION,
            text: compound::render(&syntax)?,
            scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
            scalar_references: vec![],
            package_references: refs,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        if named.byte_program_body()? != projected {
            return Err(invalid("byte program formatting changed its typed meaning"));
        }
        Ok((named, projected))
    }

    pub(super) fn byte_program_body(&self) -> Result<Value> {
        if self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || (!self.scalar_references.is_empty() && !self.is_record())
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid("invalid byte program metadata"));
        }
        if self.is_record() {
            return self.replay_record();
        }
        let (input, output, writable) = self
            .scalar_signature
            .as_deref()
            .and_then(|s| inputs(s, self.package_references.len()))
            .ok_or_else(|| invalid("missing byte program prototype"))?;
        let block = compound::parse(&self.text)?;
        compound::check_canonical(&block, &self.text)?;
        byte_program::project_with_refs(&block, &input, &output, writable, &self.package_references)
    }
}
