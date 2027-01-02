//! Deterministic named-source replay of the checked UTF-8 ownership paths.
use super::{compound, NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{owned_text::Form, DirectCall, PackageCall},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;
use syn::Block;

impl NamedFunctionText {
    pub fn from_owned_text(
        source: &str,
        signature: &FunctionSignature,
        provider: DirectCall,
        trap: Option<PackageCall>,
    ) -> Result<(Self, Value)> {
        let form = Form::of_signature(signature)
            .ok_or_else(|| invalid("expected an owned text prototype"))?;
        let text = Self {
            version: TEXT_VERSION,
            text: compound::render(&compound::parse(source)?)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: trap.into_iter().collect(),
            scalar_signature: Some(crate::function_signature_text(&signature.typed)?),
            scalar_references: vec![ScalarReference::RecordDirect {
                reference: provider,
                signature: form.provider_signature(),
            }],
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        let body = text
            .owned_text_body()?
            .ok_or_else(|| invalid("missing owned text body"))?;
        Ok((text, body))
    }

    pub(crate) fn owned_text_body(&self) -> Result<Option<Value>> {
        let Some(prototype) = self.scalar_signature.as_deref() else {
            return Ok(None);
        };
        let Some(form) = Form::of_prototype(prototype) else {
            return Ok(None);
        };
        let [ScalarReference::RecordDirect {
            reference,
            signature,
        }] = self.scalar_references.as_slice()
        else {
            return Err(invalid("owned text requires one exact local provider"));
        };
        if signature != &form.provider_signature()
            || self.version != TEXT_VERSION
            || self.text.len() > crate::MAX_RECORD
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid("invalid owned text metadata"));
        }
        let trap = match (form, self.package_references.as_slice()) {
            (Form::PushChar, []) => None,
            (Form::Copy | Form::Append, [trap]) => Some(trap.clone()),
            _ => return Err(invalid("invalid owned text trap metadata")),
        };
        let syntax = compound::parse(&self.text)?;
        compound::check_canonical(&syntax, &self.text)?;
        let signature = super::ordinary_scalar::stored_signature(prototype)?;
        if let Some(call) = &trap {
            crate::canonical_ast::c_string::match_abort(&syntax, call)?;
        }
        check(form, &signature, &syntax)?;
        form.body(reference.clone(), trap).map(Some)
    }
}

fn check(form: Form, signature: &FunctionSignature, block: &Block) -> Result<()> {
    let invalid_shape = || invalid("expected the checked UTF-8 transfer and exact provider calls");
    // A moved owner can be shadowed by the success binding. Match the
    // slot at each use, including the input to the binding's initializer.
    let provider = form.provider_path(block).ok_or_else(invalid_shape)?;
    let abort = crate::canonical_ast::c_string::abort_path(block);
    if form != Form::PushChar && abort.is_none() { return Err(invalid_shape()); }
    let expected: Block = match form {
        Form::PushChar => syn::parse_quote!({
            let mut buffer = [0u8; 4];
            let encoded = text::encode_scalar(other, &mut buffer);
            #provider(value, encoded);
        }),
        Form::Append => syn::parse_quote!({
            let bytes = text::bytes(other);
            let mut owner = text::take_bytes(value);
            allocation::reserve(&mut owner, slice::len(bytes));
            if !#provider(&mut owner, bytes) {
                #abort();
            }
            *value = match allocation::into_utf8(owner) {
                Ok(text) => text,
                Err(_) => #abort(),
            };
        }),
        Form::Copy => syn::parse_quote!({
            let bytes = text::bytes(value);
            let mut owner: Allocation<U8> = allocation::values(slice::len(bytes));
            if !#provider(&mut owner, bytes) {
                #abort();
            }
            match allocation::into_utf8(owner) {
                Ok(text) => text,
                Err(_) => #abort(),
            }
        }),
    };
    let parameters: &[&str] = if form == Form::Copy {
        &["value"]
    } else {
        &["value", "other"]
    };
    if !compound::matches_bindings(block, expected, signature, parameters)? {
        return Err(invalid_shape());
    }
    Ok(())
}

#[test]
fn renamed_utf8_copy_keeps_the_exact_borrow() {
    let manifest = crate::Manifest {
        language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let signature = crate::parse_function_signature(&manifest, "(value: Utf8) -> Text").unwrap();
    let block: Block = syn::parse_quote!({
        let bytes = text::bytes(value);
        let mut owner: Allocation<U8> = allocation::values(slice::len(bytes));
        if !storage::bounded::copy(&mut owner, bytes) { builtin::trap(); }
        match allocation::into_utf8(owner) {
            Ok(text) => text,
            Err(_) => builtin::trap(),
        }
    });
    // Replay receives canonical text, including the compact final match arm.
    let source = compound::render(&block).unwrap();
    check(Form::Copy, &signature, &compound::parse(&source).unwrap()).unwrap();
    for changed in [
        source.replace("&mut owner", "&owner"),
        source.replace("storage::bounded::copy", "copy"),
    ] {
        assert_ne!(source, changed);
        assert!(check(Form::Copy, &signature, &compound::parse(&changed).unwrap()).is_err());
    }
}
