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
        1..=3 => {
            let [a, b] = super::vector_concat::parameters(text)?;
            Some((a, b, false))
        }
        _ => None,
    }
}

use byte_program::records;
use crate::canonical_ast::{PackageCall, PackageCallSignature};

// Package references on the original wire carry hashes alone. Retain the exact
// prototype only where it cannot be reconstructed from the historical layout.
const DECLARATIONS: &str = "// vector.declarations = ";

fn header(signatures: &[PackageCallSignature]) -> Result<String> {
    let declarations = signatures.iter().map(|signature| match signature {
        PackageCallSignature::Specialized { declaration, .. } => declaration.as_deref(),
        _ => None,
    }).collect::<Vec<_>>();
    if declarations.iter().all(Option::is_none) { return Ok(String::new()); }
    Ok(format!("{DECLARATIONS}{}\n", serde_json::to_string(&declarations)?))
}

pub(super) fn author(
    package: Option<&crate::Package>, refs: &[PackageCall], block: &syn::Block,
) -> Result<(String, Vec<PackageCallSignature>)> {
    let signatures = if let Some(package) = package {
        refs.iter().map(|r| {
            let row = package.tables["function_signatures"].get(&r.function_signature_hash)
                .ok_or_else(|| invalid("unresolved vector prototype"))?;
            let text = row["function_signature_content"].as_str()
                .ok_or_else(|| invalid("missing vector prototype"))?;
            PackageCallSignature::byte_vector_with_declaration(r, text)
        }).collect::<Result<Vec<_>>>()?
    } else {
        byte_program::legacy_signatures(refs)?
    };
    Ok((header(&signatures)? + &compound::render(block)?, signatures))
}

pub(super) fn replay(
    text: &str, refs: &[PackageCall],
) -> Result<(syn::Block, Vec<PackageCallSignature>)> {
    let (body, signatures) = if let Some(rest) = text.strip_prefix(DECLARATIONS) {
        let (line, body) = rest.split_once('\n').ok_or_else(|| invalid("missing vector body"))?;
        let texts: Vec<Option<String>> = serde_json::from_str(line)?;
        if texts.len() != refs.len() || texts.len() > 3 {
            return Err(invalid("incorrect vector prototype count"));
        }
        let signatures = refs.iter().zip(texts).map(|(r, text)| match text {
            Some(text) => PackageCallSignature::byte_vector_with_declaration(r, &text),
            None => PackageCallSignature::byte_vector(r),
        }).collect::<Result<Vec<_>>>()?;
        if header(&signatures)? + body != text {
            return Err(invalid("noncanonical vector declaration metadata"));
        }
        (body, signatures)
    } else {
        (text, byte_program::legacy_signatures(refs)?)
    };
    let block = compound::parse(body)?;
    compound::check_canonical(&block, body)?;
    Ok((block, signatures))
}

impl NamedFunctionText {
    pub fn from_byte_record(
        package: &crate::Package,
        signature: &FunctionSignature,
        source: &str,
        refs: Vec<crate::canonical_ast::PackageCall>,
    ) -> Result<(Self, Value)> {
        let block = compound::parse(source)?;
        let prototype = crate::function_signature_text(&signature.typed)?;
        let (text, signatures) = author(Some(package), &refs, &block)?;
        let ast = records::project_typed(&block, &prototype, &refs, &signatures, &|r| {
            records::declaration(package, r)
        })?;
        let named = Self {
            version: TEXT_VERSION,
            text,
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
                return !self.vector_concat().is_ok_and(|body| body.is_some())
                    && self.replay_record().is_ok();
            }
            self.replay_record().is_ok()
        })
    }

    fn replay_record(&self) -> Result<Value> {
        let (syntax, signatures) = replay(&self.text, &self.package_references)?;
        let ast = records::project_typed(
            &syntax,
            self.scalar_signature
                .as_deref()
                .ok_or_else(|| invalid("missing prototype"))?,
            &self.package_references,
            &signatures,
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
        if self.package_references.len() == 2 && self.vector_concat().is_ok_and(|body| body.is_some()) {
            return false;
        }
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
        Self::from_byte_program_checked(None, signature, source, refs)
    }

    pub fn from_byte_program_in(
        package: &crate::Package, signature: &FunctionSignature, source: &str, refs: Vec<PackageCall>,
    ) -> Result<(Self, Value)> {
        Self::from_byte_program_checked(Some(package), signature, source, refs)
    }

    fn from_byte_program_checked(
        package: Option<&crate::Package>, signature: &FunctionSignature, source: &str, refs: Vec<PackageCall>,
    ) -> Result<(Self, Value)> {
        let (input, output, writable) = inputs(
            &crate::function_signature_text(&signature.typed)?,
            refs.len(),
        )
        .ok_or_else(|| invalid("expected byte program parameters"))?;
        let syntax = compound::parse(source)?;
        let (text, signatures) = author(package, &refs, &syntax)?;
        let projected = byte_program::project_typed(&syntax, &input, &output, writable, &refs, &signatures)?;
        let named = Self {
            version: TEXT_VERSION,
            text,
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
        let (block, signatures) = replay(&self.text, &self.package_references)?;
        byte_program::project_typed(&block, &input, &output, writable, &self.package_references, &signatures)
    }
}

#[cfg(test)]
mod vector_tests {
    use super::*;

    #[test]
    fn replay_renamed_vector_declarations_and_only_used_operations() -> Result<()> {
        let manifest = crate::canonical_ast::file_acquisition::manifest();
        let mut package = crate::Package::empty(manifest.clone()).as_unified_profile()?;
        let contract = crate::canonical_ast::empty_length_contract().to_owned();
        let mut provider = |name: &str, text: &str| -> Result<PackageCall> {
            let signature = crate::parse_function_signature(&manifest, text)?;
            let pin = package.stage_function_signature(&signature.typed)?;
            let path = format!("buffers.{name}");
            Ok(PackageCall {
                package_slot: "buffers".into(),
                required_interface_hash: crate::semantic_identity::interface_hash(&path, &contract, &pin)?,
                qualified_interface: path,
                required_contract_hash: contract.clone(),
                function_signature_hash: pin,
            })
        };
        let copy = provider("duplicate", "<Item>(data: CloneSequence<Item>) -> Vector<Item>")?;
        let extend = provider("grow", "<Item>(dst: MutVector<Item>, data: CloneSequence<Item>) -> Unit")?;
        let push = provider("emit", "<Item>(dst: MutVector<Item>, data: Item) -> Unit")?;
        let caller = crate::parse_function_signature(&manifest, "(left: ByteSlice, right: ByteSlice) -> ByteVec")?;
        let concat = "{ let mut out = buffers::duplicate(left); buffers::grow(out, right); out }";
        let (mut named, ast) = NamedFunctionText::from_vector_concat_in(
            &package, concat, &caller, copy.clone(), extend.clone(),
        )?;
        assert_eq!(named.project(&contract)?, serde_json::to_value(ast)?);
        assert!(named.text.starts_with(DECLARATIONS));
        named.text = named.text.replace("Item", "Other");
        assert!(named.project(&contract).is_err());
        assert!(NamedFunctionText::from_vector_concat_in(
            &package, &concat.replace("buffers::grow", "other::grow"), &caller, copy.clone(), extend.clone(),
        ).is_err());
        let source = "{ let mut out = buffers::duplicate(left); buffers::emit(out, 5u8); out }";
        let (named, ast) = NamedFunctionText::from_byte_program_in(
            &package, &caller, source, vec![copy.clone(), push.clone()],
        )?;
        assert_eq!(named.project(&contract)?, ast);
        for refs in [
            vec![copy.clone(), extend.clone(), push.clone()],
            vec![push.clone(), copy.clone()],
            vec![copy.clone(), copy.clone()],
            vec![copy],
        ] {
            assert!(NamedFunctionText::from_byte_program_in(&package, &caller, source, refs).is_err());
        }
        Ok(())
    }
}
