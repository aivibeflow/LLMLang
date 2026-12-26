//! Deterministic named-source replay of the checked UTF-8 ownership paths.
use super::{compound, NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{owned_text::Form, DirectCall, PackageCall},
    invalid, FunctionSignature, Result,
};
use serde_json::Value;
use std::collections::BTreeSet;
use syn::{Block, Expr, Ident, Pat, Stmt};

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
        check(form, prototype, &syntax)?;
        form.body(reference.clone(), trap).map(Some)
    }
}

fn local_name(statement: &Stmt) -> Option<&Ident> {
    let Stmt::Local(local) = statement else {
        return None;
    };
    let pattern = match &local.pat {
        Pat::Type(typed) => typed.pat.as_ref(),
        pat => pat,
    };
    let Pat::Ident(binding) = pattern else {
        return None;
    };
    Some(&binding.ident)
}

fn success_name(expression: &Expr) -> Option<&Ident> {
    let Expr::Match(branch) = expression else {
        return None;
    };
    let Pat::TupleStruct(success) = &branch.arms.first()?.pat else {
        return None;
    };
    let Pat::Ident(value) = success.elems.first()? else {
        return None;
    };
    Some(&value.ident)
}

fn check(form: Form, prototype: &str, block: &Block) -> Result<()> {
    let invalid_shape = || invalid("expected the checked UTF-8 transfer and exact provider calls");
    let params = prototype.strip_prefix('(').ok_or_else(invalid_shape)?;
    let value: Ident = syn::parse_str(params.split_once(':').ok_or_else(invalid_shape)?.0)
        .map_err(|_| invalid_shape())?;
    let other: Option<Ident> = params
        .split_once(", ")
        .map(|(_, rest)| {
            syn::parse_str(rest.split_once(':').ok_or_else(invalid_shape)?.0)
                .map_err(|_| invalid_shape())
        })
        .transpose()?;
    let [first, second, ..] = block.stmts.as_slice() else {
        return Err(invalid_shape());
    };
    let first = local_name(first).ok_or_else(invalid_shape)?;
    let second = local_name(second).ok_or_else(invalid_shape)?;
    let mut names = vec![&value, first, second];
    names.extend(other.as_ref());

    let expected: Block = if form == Form::PushChar {
        let other = other.as_ref().ok_or_else(invalid_shape)?;
        syn::parse_quote!({
            let mut #first = [0u8; 4];
            let #second = text::encode_scalar(#other, &mut #first);
            stdlib::push_str(#value, #second);
        })
    } else if form == Form::Append {
        let other = other.as_ref().ok_or_else(invalid_shape)?;
        let Some(Stmt::Expr(Expr::Assign(assign), Some(_))) = block.stmts.last() else {
            return Err(invalid_shape());
        };
        let text = success_name(&assign.right).ok_or_else(invalid_shape)?;
        names.push(text);
        syn::parse_quote!({
            let #first = text::bytes(#other);
            let mut #second = text::take_bytes(#value);
            allocation::reserve(&mut #second, slice::len(#first));
            if !stdlib::append_bytes(&mut #second, #first) { builtin::trap(); }
            *#value = match allocation::into_utf8(#second) {
                Ok(#text) => #text,
                Err(_) => builtin::trap(),
            };
        })
    } else {
        let Some(Stmt::Expr(conversion, None)) = block.stmts.last() else {
            return Err(invalid_shape());
        };
        let text = success_name(conversion).ok_or_else(invalid_shape)?;
        names.push(text);
        syn::parse_quote!({
            let #first = text::bytes(#value);
            let mut #second: Allocation<U8> = allocation::values(slice::len(#first));
            if !stdlib::append_bytes(&mut #second, #first) { builtin::trap(); }
            match allocation::into_utf8(#second) {
                Ok(#text) => #text,
                Err(_) => builtin::trap(),
            }
        })
    };
    if names
        .iter()
        .map(|name| name.to_string().trim_start_matches("r#").to_owned())
        .collect::<BTreeSet<_>>()
        .len()
        != names.len()
        || compound::render(block)? != compound::render(&expected)?
    {
        return Err(invalid_shape());
    }
    Ok(())
}
