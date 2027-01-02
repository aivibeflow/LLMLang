//! Name-preserving template of the compiler's eight-field projector.

pub(super) const CALLS: [&str; 8] = [
    "__root_field_reader",
    "__root_launcher_rewrite",
    "__root_renderer_rewrite",
    "__root_validator",
    "__root_join",
    "__root_offset",
    "__root_read",
    "__root_operand_guard",
];

pub(super) const SOURCE: &str = r#"{
    let __length = slice::len(__input);
    let mut __starts = [0 as USize; 8];
    let mut __ends = [0 as USize; 8];
    let mut __offset: USize = 0;
    let mut __field: USize = 0;
    while __field < 8 {
        let __end = call("__root_field_reader", "__scan_contract", __input, __offset);
        if __end > __length {
            return __vector_clone_path(b"");
        }
        __offset += 4;
        if __field == 0 || __field == 2 || __field == 3 || __field == 6 {
            if __end - __offset != 64 {
                return __vector_clone_path(b"");
            }
            let mut __byte = __offset;
            while __byte < __end {
                match __input[__byte] {
                    b'0'..=b'9' | b'a'..=b'f' => (),
                    _ => return __vector_clone_path(b""),
                }
                __byte += 1;
            }
        }
        __starts[__field] = __offset;
        __ends[__field] = __end;
        __offset = __end;
        __field += 1;
    }

    let __platform_ok = if __source_mode == 4 {
        &__input[__starts[4]..__ends[4]] == b"x86_64" && &__input[__starts[5]..__ends[5]] == b"linux"
    } else {
        __starts[4] == __ends[4] && __starts[5] == __ends[5]
    };
    if __offset != __length || !__platform_ok

        || &__input[__starts[0]..__ends[0]] != __implementation
        || &__input[__starts[2]..__ends[2]] != __contract
        || &__input[__starts[3]..__ends[3]] != __signature
        || &__input[__starts[6]..__ends[6]] != __signature {
        return __vector_clone_path(b"");
    }
    let __source_signature = &__input[__starts[7]..__ends[7]];
    let __body = &__input[__starts[1]..__ends[1]];



    if __source_mode == 4 {
        if __source_signature != b"() -> U8" || __implementation != b"__row_launcher_key"
            || __contract != b"__empty_function_contract" || __links != b"__row_launcher_link" {
            return __vector_clone_path(b"");
        }
        return call("__root_launcher_rewrite", "__scan_contract", __body);
    }
    if __source_mode == 3 {
        if __source_signature != b"(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec"
            || __implementation != b"__row_renderer_key"
            || __contract != b"__empty_function_contract"
            || __signature != b"__row_renderer_signature"
            || __links != b"__row_projector_renderer_links" {
            return __vector_clone_path(b"");
        }
        return call("__root_renderer_rewrite", "__scan_contract", __body);
    }
    if __source_mode == 2 {
        if __source_signature != b"(input: ByteSlice, callee_arity: U8) -> Bool" {
            return __vector_clone_path(b"");
        }
        return call("__root_validator", "__scan_contract", __body, __links);
    }
    if __source_mode == 1 {

        if __source_signature != b"(input: ByteSlice, count: I32) -> I32" || slice::len(__links) != 256
            || __implementation == &__links[..64] || __implementation == &__links[128..192] {
            return __vector_clone_path(b"");
        }
        return call("__root_join", "__scan_contract", __body, __links);
    }
    if __source_signature == b"(index: I32) -> I32" {
        return call("__root_offset", "__scan_contract", __body);
    }
    if __source_signature == b"(input: ByteSlice, offset: I32) -> I32" {
        return call("__root_read", "__scan_contract", __body);
    }
    if __source_signature != b"(length: I32, capacity: I32) -> I32" {
        return __vector_clone_path(b"");
    }
    let mut __operands = [0_u8; 4];
    if !call("__root_operand_guard", "__scan_contract", __body, &mut __operands[..]) {
        return __vector_clone_path(b"");
    }
    let mut __frame = __vector_clone_path(b"LSX\x02p\x00\x00\x00\x00p\x01\x00\x00\x00");
    __vector_extend_path(__frame, &[b'<', __operands[0], __operands[1], 0, 0]);
    __vector_extend_path(__frame, b"b\x02\x06\x00\x00");
    __vector_extend_path(__frame, &[b'c', 0, 0, 0, __operands[2]]);
    __vector_extend_path(__frame, b"r\x04\x00\x00\x00");
    __vector_extend_path(__frame, &[b'c', 0, 0, 0, __operands[3]]);
    __frame
}"#;

// A current projection is always interpreted inside the resolved input
// environment. The older grammar above remains the context-free form.
use super::{match_tokens, projector_references, render_bindings, Form, NamedFunctionText};
use crate::{canonical_ast::DirectCall, invalid, Result};
use proc_macro2::{Literal, TokenStream};
use std::collections::BTreeMap;

pub(crate) struct CurrentGrammar {
    template: TokenStream,
    bindings: BTreeMap<String, String>,
    canonical: NamedFunctionText,
}

impl CurrentGrammar {
    /// Reuse the checked name environment, traversal and portable continuation.
    /// Generate the three complete input predicates from the resolved records.
    pub(crate) fn derive(
        stored: &NamedFunctionText,
        calls: &[DirectCall; 8],
        inputs: [(&crate::semantic_identity::SemanticFunction, &str); 3],
    ) -> Result<Self> {
        let (form, mut bindings) = stored.parse()?;
        if !matches!(form, Form::RowProjector) {
            return Err(invalid("expected stored row grammar"));
        }
        let source = SOURCE.replace("__empty_function_contract", super::empty_function_contract());
        let (prefix, rest) = source
            .split_once("if __source_mode == 4 {\n        if __source_signature")
            .ok_or_else(|| invalid("missing row dispatch boundary"))?;
        let (_, suffix) = rest
            .split_once("if __source_mode == 1 {")
            .ok_or_else(|| invalid("missing portable continuation"))?;
        let mut grammar = prefix.replacen(
            "if __source_mode == 4 {",
            "if __source_mode == 4 || __source_mode == 3 || __source_mode == 2 {",
            1,
        );
        for (index, (entry, links)) in inputs.into_iter().enumerate() {
            let mode = 4 - index;
            let signature = [
                crate::canonical_ast::ordinary_run_frame::SIGNATURE,
                crate::canonical_ast::byte_renderer_source::reserved::SIGNATURE,
                crate::canonical_ast::frame_validator::SIGNATURE,
            ][index];
            let source = &entry
                .named_text
                .as_ref()
                .ok_or_else(|| invalid("missing input source"))?
                .text;
            grammar.push_str(&format!(
                "if __source_mode == {mode} {{ if __source_mode != {mode}"
            ));
            for (name, data) in [
                ("__implementation", entry.impl_hash.as_str()),
                ("__contract", entry.provided_contract_hash.as_str()),
                ("__signature", entry.function_signature_hash.as_str()),
                ("__links", links),
                ("__source_signature", signature),
                ("__body", source.as_str()),
            ] {
                grammar.push_str(&format!(
                    " || {name} != {}",
                    Literal::byte_string(data.as_bytes())
                ));
            }
            let callee = CALLS[index + 1];
            let extra = if mode == 2 { ", __links" } else { "" };
            grammar.push_str(&format!(
                r#" {{ return __vector_clone_path(b""); }}
                return call("{callee}", "__scan_contract", __body{extra}); }}"#
            ));
        }
        grammar.push_str("if __source_mode == 1 {");
        grammar.push_str(suffix);
        let template: TokenStream = grammar
            .parse()
            .map_err(|_| invalid("invalid current row grammar"))?;
        bindings.retain(|name,_|!name.starts_with("__row_"));
        for (marker, call) in CALLS.into_iter().zip(calls) {
            call.validate()?;
            if bindings.get("__scan_contract") != Some(&call.required_contract_hash) {
                return Err(invalid("inconsistent current row call contract"));
            }
            bindings.insert(marker.into(), call.impl_hash.clone());
        }
        let mut canonical = stored.clone();
        canonical.text = render_bindings(template.clone(), &bindings).to_string();
        if canonical.text.len() > crate::MAX_RECORD {
            return Err(invalid("current row text exceeds record bound"));
        }
        syn::parse_str::<syn::Block>(&canonical.text)
            .map_err(|_| invalid("invalid current row syntax"))?;
        Ok(Self {
            canonical,
            template,
            bindings,
        })
    }

    pub(crate) fn render(&self) -> NamedFunctionText {
        self.canonical.clone()
    }

    pub(crate) fn replay(&self, text: &NamedFunctionText) -> Result<[DirectCall; 8]> {
        if text.text.len() > crate::MAX_RECORD {
            return Err(invalid("oversized current row projection"));
        }
        let tokens = text
            .text
            .parse()
            .map_err(|_| invalid("invalid current row tokens"))?;
        let mut found = BTreeMap::new();
        if !match_tokens(self.template.clone(), tokens, &mut found)
            || found != self.bindings
            || text != &self.canonical
        {
            return Err(invalid(
                "current row differs from selected typed input or provider",
            ));
        }
        Ok(projector_references(&found))
    }
}

#[test]
fn historical_renderer_links_are_checked_like_current_links() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/bootstrap_rust_compiller");
    let package = crate::load(&path, &[crate::CALLABLE_EFFECTS_LANGUAGE_VERSION], Default::default()).unwrap();
    let historical = crate::canonical_ast::seed_catalog::historical_renderer_links();
    for (key, row) in &package.tables["functions"] {
        if !row["named_text"]["text"].as_str().is_some_and(|s| s.contains("!= b\"")) {
            continue;
        }
        let f = crate::semantic_identity::SemanticFunction::from_row(key, row).unwrap();
        let Some(mut text) = f.named_text else { continue };
        let Ok(Some(links)) = text.row_projector_renderer_links() else { continue };
        assert_eq!(text.command_links().unwrap(), Some(links.clone()));
        text.text = text.text.replace(std::str::from_utf8(&links).unwrap(), &historical);
        assert_eq!(text.command_links().unwrap().as_deref(), Some(historical.as_bytes()));
        return;
    }
    panic!("missing maintained renderer guard");
}
