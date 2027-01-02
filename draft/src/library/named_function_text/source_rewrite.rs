//! Named reconstruction of the two source-pinned compiler transducers.
use crate::canonical_ast::source_rewrite::SourceRewrite;
use crate::{invalid, Result};
use proc_macro2::{Delimiter, Group, Literal, TokenStream, TokenTree};
use std::collections::BTreeMap;

macro_rules! rewrite_source {
    ($quoted:literal, $count:literal, $comma:literal) => {
        concat!(
            r#"{
    if __input != b"__rewrite_input" { return __vector_clone_path(b""); }
    let __operands = [__rewrite_operands];
    let __lowered = [__rewrite_lowered];
    let mut __output = __vector_clone_path(b"__rewrite_prefix""#, $comma, r#");
    let __limit = slice::len(__input);
    let mut __cursor: USize = 0;
    let mut __unchanged: USize = 0;
    while __cursor < __limit {
"#, $quoted, r#"
        let mut __slot: USize = 0;
        while __slot < "#, $count, r#" {
            let __prefix = __operands[__slot];
            let __width = slice::len(__prefix);
            if __width <= __limit - __cursor && &__input[__cursor..__cursor + __width] == __prefix {
                __vector_extend_path(__output, &__input[__unchanged..__cursor]);
                __vector_extend_path(__output, __lowered[__slot]);
                __cursor += __width;
                __unchanged = __cursor;
                break;
            }
            __slot += 1;
        }
        if __slot == "#, $count, r#" {
            __cursor += 1;
        }
    }
    __vector_extend_path(__output, &__input[__unchanged..]);
    __output
}"#
        )
    };
}
pub(super) const VALIDATOR: &str = rewrite_source!("", "13", "");
pub(super) const RENDERER: &str = rewrite_source!(
    r#"
        let __byte = __input[__cursor];
        if __byte == b'"' || __byte == 39 {
            __cursor += 1;
            while __cursor < __limit && __input[__cursor] != __byte {
                if __input[__cursor] == b'\\' {
                    __cursor += 1;
                    if __cursor == __limit { return __vector_clone_path(b""); }
                }
                __cursor += 1;
            }
            if __cursor == __limit { return __vector_clone_path(b""); }
            __cursor += 1;
            continue;
        }
"#,
    "4",
    ","
);

pub(super) const AUTHENTICATED: &str = r#"{
    let __header = if __links == b"__auth_signature_a" {
        &b"__auth_header_a"[..]
    } else if __links == b"__auth_signature_b" {
        &b"__auth_header_b"[..]
    } else if __links == b"__auth_signature_c" {
        &b"__auth_header_c"[..]
    } else {
        return __vector_clone_path(b"");
    };
    let mut __output = __vector_clone_path(__header);
    let __operands = [__rewrite_operands];
    let __lowered = [__rewrite_lowered];
    let __length = slice::len(__input);
    let mut __cursor: USize = 0;
    let mut __unchanged: USize = 0;
    while __cursor < __length {
        let __byte = __input[__cursor];
        if __byte == b'"' || __byte == 39 {
            __cursor += 1;
            while __cursor < __length && __input[__cursor] != __byte {
                if __input[__cursor] == b'\\' {
                    __cursor += 1;
                    if __cursor == __length {
                        return __vector_clone_path(b"");
                    }
                }
                __cursor += 1;
            }
            if __cursor == __length {
                return __vector_clone_path(b"");
            }
            __cursor += 1;
            continue;
        }
        let mut __slot: USize = 0;
        let __count = slice::len(&__operands[..]);
        while __slot < __count {
            let __prefix = __operands[__slot];
            let __width = slice::len(__prefix);
            if __width <= __length - __cursor && &__input[__cursor..__cursor + __width] == __prefix {
                __vector_extend_path(__output, &__input[__unchanged..__cursor]);
                __vector_extend_path(__output, __lowered[__slot]);
                __cursor += __width;
                __unchanged = __cursor;
                break;
            }
            __slot += 1;
        }
        if __slot == __count {
            __cursor += 1;
        }
    }
    __vector_extend_path(__output, &__input[__unchanged..__length]);
    __output
}"#;

pub(super) fn authenticated(
    fields: &BTreeMap<String, String>,
) -> Result<crate::canonical_ast::source_rewrite::AuthenticatedRewrite> {
    let pair = |signature: &str, header: &str| Ok::<_, crate::Error>((bytes(&fields[signature])?, bytes(&fields[header])?));
    let table_at = |name: &str| table(fields[name].parse().map_err(|_| invalid("invalid source rewrite table"))?);
    Ok(crate::canonical_ast::source_rewrite::AuthenticatedRewrite {
        headers: [
            pair("__auth_signature_a", "__auth_header_a")?,
            pair("__auth_signature_b", "__auth_header_b")?,
            pair("__auth_signature_c", "__auth_header_c")?,
        ],
        operands: table_at("__rewrite_operands")?,
        replacements: table_at("__rewrite_lowered")?,
    })
}

pub(super) fn literal_marker(literal: &Literal) -> Option<&'static str> {
    match literal.to_string().as_str() {
        "b\"__auth_header_c\"" => Some("__auth_header_c"),
        "b\"__auth_header_b\"" => Some("__auth_header_b"),
        "b\"__auth_header_a\"" => Some("__auth_header_a"),
        "b\"__auth_signature_c\"" => Some("__auth_signature_c"),
        "b\"__auth_signature_b\"" => Some("__auth_signature_b"),
        "b\"__auth_signature_a\"" => Some("__auth_signature_a"),
        "b\"__rewrite_input\"" => Some("__rewrite_input"),
        "b\"__rewrite_prefix\"" => Some("__rewrite_prefix"),
        "b\"__join_chunk_0\"" => Some("__join_chunk_0"),
        "b\"__join_chunk_1\"" => Some("__join_chunk_1"),
        "b\"__join_chunk_2\"" => Some("__join_chunk_2"),
        "b\"__join_chunk_3\"" => Some("__join_chunk_3"),
        "b\"__validator_shape\"" => Some("__validator_shape"),
        "b\"__guard_epilogue\"" => Some("__guard_epilogue"),
        "b\"__guard_prologue\"" => Some("__guard_prologue"),
        "b\"__guard_source_signature\"" => Some("__guard_source_signature"),
        "b\"__guard_signature\"" => Some("__guard_signature"),
        "b\"__guard_implementation\"" => Some("__guard_implementation"),
        "b\"__guard_links\"" => Some("__guard_links"),
        other => other.strip_prefix("b\"").and_then(|value| value.strip_suffix('"'))
            .and_then(|value| super::command_rewrite::BYTE_MARKERS.iter().copied().find(|marker| *marker == value)),
    }
}

pub(super) fn group_marker(group: &Group) -> Option<&'static str> {
    if group.delimiter() != Delimiter::Bracket {
        return None;
    }
    let mut tokens = group.stream().into_iter();
    let (Some(TokenTree::Ident(identifier)), None) = (tokens.next(), tokens.next()) else {
        return None;
    };
    match identifier.to_string().as_str() {
        "__rewrite_operands" => Some("__rewrite_operands"),
        "__rewrite_lowered" => Some("__rewrite_lowered"),
        "__join_tokens" => Some("__join_tokens"),
        "__validator_heads" => Some("__validator_heads"),
        "__validator_tails" => Some("__validator_tails"),
        other => super::command_rewrite::TABLE_MARKERS.iter().copied().find(|marker| *marker == other),
    }
}

pub(super) fn bytes(source: &str) -> Result<Vec<u8>> {
    let token: syn::LitByteStr =
        syn::parse_str(source).map_err(|_| invalid("expected a byte literal"))?;
    if !token.suffix().is_empty() {
        return Err(invalid("source rewrite byte literal cannot have a suffix"));
    }
    let bytes = token.value();
    if bytes.len() > crate::MAX_RECORD {
        return Err(invalid(
            "source rewrite byte literal exceeds the record limit",
        ));
    }
    Ok(bytes)
}

pub(super) fn table(input: TokenStream) -> Result<Vec<Vec<u8>>> {
    let mut tokens = input.into_iter();
    let mut entries = Vec::new();
    while let Some(token) = tokens.next() {
        if !matches!(token, TokenTree::Punct(ref p) if p.as_char() == '&') {
            return Err(invalid("source rewrite operands require shared byte views"));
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
                "source rewrite operands require whole-literal views",
            ));
        }
        entries.push(bytes(&literal.to_string())?);
        match tokens.next() {
            Some(TokenTree::Punct(comma)) if comma.as_char() == ',' => {}
            None => break,
            _ => return Err(invalid("expected a source rewrite operand separator")),
        }
    }
    Ok(entries)
}

pub(super) fn render_table(table: Vec<Vec<u8>>) -> TokenStream {
    table
        .into_iter()
        .flat_map(|bytes| {
            let literal = Literal::byte_string(&bytes);
            format!("&{literal}[..],").parse::<TokenStream>().expect("canonical table entry")
        })
        .collect()
}

pub(super) fn data(
    fields: &BTreeMap<String, String>,
    preserve_quotes: bool,
) -> Result<SourceRewrite> {
    let table_at = |name| {
        table(
            fields[name]
                .parse()
                .map_err(|_| invalid("invalid source rewrite operand table"))?,
        )
    };
    Ok(SourceRewrite {
        input: bytes(&fields["__rewrite_input"])?,
        operands: table_at("__rewrite_operands")?,
        replacements: table_at("__rewrite_lowered")?,
        prefix: bytes(&fields["__rewrite_prefix"])?,
        preserve_quotes,
    })
}
