//! Source-driven scalar-token lowering for the bootstrap compiler.
//!
//! The result is an intermediate body. It carries no implementation admission,
//! callable ABI, provider resolution or function wrapper.

use super::owned_linux_projection;
use crate::{invalid, Result};
use quote::ToTokens;
use serde::{Deserialize, Serialize};
use syn::{parse_quote, Block, Expr, ExprIf, ExprMatch, Stmt};

pub const VERSION: &str = "scalar-token-body/v1";
pub const HEADER: &[u8] = b"LLMLANG-BOOTSTRAP-SCALAR-TOKENS/1\n";

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "WireProfile", into = "WireProfile")]
pub struct Profile {
    pub builtin: String,
    pub vector_provider: String,
}

// Frozen v1 field names. These are ordered publication digests, never
// lookup slots. The launcher checks both against the resolved graph.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireProfile {
    builtin: String,
    stdlib: String,
}

impl From<Profile> for WireProfile {
    fn from(profile: Profile) -> Self {
        Self {
            builtin: profile.builtin,
            stdlib: profile.vector_provider,
        }
    }
}

impl TryFrom<WireProfile> for Profile {
    type Error = String;

    fn try_from(wire: WireProfile) -> std::result::Result<Self, Self::Error> {
        let profile = Self {
            builtin: wire.builtin,
            vector_provider: wire.stdlib,
        };
        profile.links().map_err(|e| e.to_string())?;
        Ok(profile)
    }
}

impl Profile {
    pub fn links(&self) -> Result<String> {
        crate::check_hash(&self.builtin)?;
        crate::check_hash(&self.vector_provider)?;
        Ok(format!("{}{}", self.builtin, self.vector_provider))
    }

    fn branch(&self, fallback: &ExprIf) -> Result<ExprIf> {
        let literal = |bytes: &[u8]| syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
        let profile_links = literal(self.links()?.as_bytes());
        let header = literal(HEADER);
        let [linux_selector, portable_selector] = SELECTORS.map(|name| literal(name.as_bytes()));
        let push = |value: Expr| -> Expr {
            parse_quote!(match allocation::push(&mut token_output, #value) {
                Ok(()) => (),
                Err(_) => return 2,
            })
        };
        let push_header = push(parse_quote!(token_header[at]));
        let push_byte = push(parse_quote!(value));
        Ok(parse_quote! {
            if mode == 11 && (&args[0][..] == #linux_selector
                || &args[0][..] == #portable_selector) {
                let source_token_profile = #profile_links;
                if &links[..written] != source_token_profile { return 1; }
                let length = slice::len(bytes);
                let mut starts = [0 as USize; 8];
                let mut ends = [0 as USize; 8];
                let mut offset: USize = 0;
                let mut field: USize = 0;
                while field < 8 {
                    if length - offset < 4 { return 1; }
                    let size = (bytes[offset] as USize)
                        | ((bytes[offset + 1] as USize) << 8)
                        | ((bytes[offset + 2] as USize) << 16)
                        | ((bytes[offset + 3] as USize) << 24);
                    offset += 4;
                    if size > length - offset { return 1; }
                    starts[field] = offset;
                    offset += size;
                    ends[field] = offset;
                    field += 1;
                }
                if offset != length || starts[1] == ends[1] || starts[7] == ends[7] {
                    return 1;
                }
                field = 0;
                while field < 3 {
                    let slot = if field == 0 { 0 } else { field + 1 };
                    let pin = &bytes[starts[slot]..ends[slot]];
                    if slice::len(pin) != 64 || pin != &args[field + 1][..] { return 1; }
                    let mut digit: USize = 0;
                    while digit < 64 {
                        match pin[digit] { b'0'..=b'9' | b'a'..=b'f' => (), _ => return 1, }
                        digit += 1;
                    }
                    field += 1;
                }
                let arch = &bytes[starts[4]..ends[4]];
                let os = &bytes[starts[5]..ends[5]];
                let linux = &args[0][..] == #linux_selector;
                if (linux && (arch != b"x86_64" || os != b"linux"))
                    || (!linux && (arch != b"" || os != b""))
                    || &bytes[starts[6]..ends[6]] != &args[3][..] {
                    return 1;
                }
                let source = &bytes[starts[1]..ends[1]];
                let source_length = slice::len(source);
                if source[0] != b'{' || source[source_length - 1] != b'}' { return 1; }
                let token_header = #header;
                let header_length = slice::len(&token_header[..]);
                let reservation: Option<Allocation<U8>> = allocation::try_values(source_length + header_length);
                let mut token_output = match reservation { Some(owner) => owner, None => return 2 };
                let mut at: USize = 0;
                while at < header_length {
                    #push_header;
                    at += 1;
                }
                at = 0;
                let mut mark = 0_u8;
                let mut escaped = false;
                let mut word_end: USize = 0;
                let mut lower_word = false;
                while at < source_length {
                    let byte = source[at];
                    let mut value = byte;
                    if mark != 0 {
                        if escaped {
                            escaped = false;
                        } else if byte == b'\\' {
                            escaped = true;
                        } else if byte == mark {
                            mark = 0;
                        }
                    } else if at < word_end {
                        if lower_word && byte == b'S' { value = b's'; }
                    } else {
                        match byte {
                            b'"' | b'\'' => mark = byte,
                            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => {
                                word_end = at + 1;
                                while word_end < source_length {
                                    match source[word_end] {
                                        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => word_end += 1,
                                        _ => break,
                                    }
                                }
                                let word = &source[at..word_end];
                                lower_word = word == b"U8" || word == b"U16" || word == b"U32"
                                    || word == b"U64" || word == b"USize"
                                    || word == b"I8" || word == b"I16" || word == b"I32"
                                    || word == b"I64" || word == b"ISize" || word == b"Bool";
                                if lower_word { value = byte + 32; }
                                // Raw prefixes are outside the printed subset.
                                if (word == b"r" || word == b"br" || word == b"cr")
                                    && word_end < source_length
                                    && (source[word_end] == b'#' || source[word_end] == b'"') {
                                    return 1;
                                }
                            }
                            b'/' if at + 1 < source_length
                                && (source[at + 1] == b'/' || source[at + 1] == b'*') => return 1,
                            0..=8 | 11..=12 | 14..=31 | 127..=255 => return 1,
                            _ => (),
                        }
                    }
                    #push_byte;
                    at += 1;
                }
                if mark != 0 { return 1; }
                allocation::into_values(token_output)
            } else #fallback
        })
    }

    pub fn authored(&self, source: &str) -> Result<String> {
        let mut block: Block =
            syn::parse_str(source).map_err(|error| invalid(error.to_string()))?;
        if take(&mut block)?.is_some() {
            return Err(invalid("duplicate bootstrap source-token pass"));
        }
        super::bootstrap_launcher::ordinary_launch_window(&block)?;
        super::bootstrap_launcher::use_owned_command_window(&mut block);
        let projected = owned_linux_projection::projected(&mut block)
            .ok_or_else(|| invalid("missing bootstrap dispatcher"))?;
        let Expr::If(fallback) = projected.as_ref() else {
            return Err(invalid("missing bootstrap dispatcher guards"));
        };
        *projected = Box::new(Expr::If(self.branch(fallback)?));
        let arms = dispatch(&mut block)?;
        let other = arms
            .arms
            .pop()
            .ok_or_else(|| invalid("missing default selector"))?;
        arms.arms.extend(selectors());
        arms.arms.push(other);
        Ok(block.to_token_stream().to_string())
    }
}

pub(super) const SELECTORS: [&str; 2] = [
    "inspect-linux-bootstrap-tokens", "inspect-portable-bootstrap-tokens",
];

fn selectors() -> [syn::Arm; 2] {
    SELECTORS.map(|name| {
        let marker = proc_macro2::Literal::byte_string(name.as_bytes());
        parse_quote!(6 if &args[0][..] == #marker => 11,)
    })
}

fn dispatch(block: &mut Block) -> Result<&mut ExprMatch> {
    if let Some(Stmt::Local(mode)) = block.stmts.first_mut() {
        if let Some(init) = mode.init.as_mut() {
            if let Expr::Match(dispatch) = init.expr.as_mut() {
                return Ok(dispatch);
            }
        }
    }
    Err(invalid("missing bootstrap argument selector"))
}

pub fn remove_selectors(block: &mut Block) -> Result<()> {
    let arms = &mut dispatch(block)?.arms;
    let start = arms
        .len()
        .checked_sub(3)
        .ok_or_else(|| invalid("missing bootstrap token selectors"))?;
    if arms[start..start + 2]
        .iter()
        .map(ToTokens::to_token_stream)
        .map(|item| item.to_string())
        .ne(selectors()
            .iter()
            .map(ToTokens::to_token_stream)
            .map(|item| item.to_string()))
    {
        return Err(invalid("changed bootstrap token selectors"));
    }
    arms.drain(start..start + 2);
    Ok(())
}

pub fn take(block: &mut Block) -> Result<Option<Profile>> {
    let Some(projected) = owned_linux_projection::projected(block) else {
        return Ok(None);
    };
    let Expr::If(branch) = projected.as_ref() else {
        return Ok(None);
    };
    let Some(Stmt::Local(first)) = branch.then_branch.stmts.first() else {
        return Ok(None);
    };
    if !matches!(&first.pat, syn::Pat::Ident(ident) if ident.ident == "source_token_profile") {
        return Ok(None);
    }
    let links = first
        .init
        .as_ref()
        .and_then(|init| match init.expr.as_ref() {
            Expr::Lit(syn::ExprLit {
                lit: syn::Lit::ByteStr(bytes),
                ..
            }) => Some(bytes.value()),
            _ => None,
        })
        .ok_or_else(|| invalid("missing exact bootstrap source-token links"))?;
    let links =
        std::str::from_utf8(&links).map_err(|_| invalid("invalid bootstrap token links"))?;
    if links.len() != 128 || !links.is_ascii() {
        return Err(invalid("invalid bootstrap token links"));
    }
    let (builtin, vector_provider) = links.split_at(64);
    let profile = Profile {
        builtin: builtin.into(),
        vector_provider: vector_provider.into(),
    };
    let Some((_, next)) = &branch.else_branch else {
        return Err(invalid("missing stock bootstrap dispatcher"));
    };
    let Expr::If(fallback) = next.as_ref() else {
        return Err(invalid("missing stock bootstrap guards"));
    };
    if branch.to_token_stream().to_string()
        != profile.branch(fallback)?.to_token_stream().to_string()
    {
        return Err(invalid("changed bootstrap source-token operations"));
    }
    *projected = next.clone();
    remove_selectors(block)?;
    Ok(Some(profile))
}

#[test]
fn token_profile_keeps_v1_wire_order_and_checks_both_digests() {
    let mut wire = serde_json::json!({"builtin":"a".repeat(64), "stdlib":"b".repeat(64)});
    let p: Profile = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(
        p.links().unwrap(),
        ["a".repeat(64), "b".repeat(64)].concat()
    );
    assert_eq!(serde_json::to_value(p).unwrap(), wire);
    for key in ["builtin", "stdlib"] {
        let mut stale = wire.clone();
        stale[key] = serde_json::json!("invalid");
        assert!(serde_json::from_value::<Profile>(stale).is_err());
    }
    wire["extra"] = serde_json::json!("c".repeat(64));
    assert!(serde_json::from_value::<Profile>(wire).is_err());
}
