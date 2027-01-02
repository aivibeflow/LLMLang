//! Read byte literals from checked source tokens.
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use crate::{invalid, Result};

pub(super) fn bytes(source: &str) -> Result<Vec<u8>> {
    let token: syn::LitByteStr =
        syn::parse_str(source).map_err(|_| invalid("expected a byte literal"))?;
    if !token.suffix().is_empty() {
        return Err(invalid("byte literal cannot have a suffix"));
    }
    let bytes = token.value();
    if bytes.len() > crate::MAX_RECORD {
        return Err(invalid(
            "byte literal exceeds the record limit",
        ));
    }
    Ok(bytes)
}

pub(super) fn table(input: TokenStream) -> Result<Vec<Vec<u8>>> {
    let mut tokens = input.into_iter();
    let mut entries = Vec::new();
    while let Some(token) = tokens.next() {
        if !matches!(token, TokenTree::Punct(ref p) if p.as_char() == '&') {
            return Err(invalid("byte table operands require shared byte views"));
        }
        let (Some(TokenTree::Literal(literal)), Some(TokenTree::Group(window))) =
            (tokens.next(), tokens.next())
        else {
            return Err(invalid("expected a shared whole-literal view"));
        };
        let range: Vec<_> = window.stream().into_iter().collect();
        if window.delimiter() != Delimiter::Bracket
            || !matches!(range.as_slice(), [TokenTree::Punct(a), TokenTree::Punct(b)] if a.as_char() == '.' && b.as_char() == '.')
        {
            return Err(invalid(
                "byte table operands require whole-literal views",
            ));
        }
        entries.push(bytes(&literal.to_string())?);
        match tokens.next() {
            Some(TokenTree::Punct(comma)) if comma.as_char() == ',' => {}
            None => break,
            _ => return Err(invalid("expected a byte table operand separator")),
        }
    }
    Ok(entries)
}
