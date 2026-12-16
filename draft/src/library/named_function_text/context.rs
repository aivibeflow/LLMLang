//! Exact source context for compound bodies that cannot infer parameter types.
use super::{owned, range};
use crate::{canonical_ast::ScalarBody, invalid, Result};
use syn::{Block, Ident};

pub(super) enum Context {
    Move(Ident),
    Append { output: Ident, input: Ident },
    Range(Vec<Ident>),
}

impl Context {
    pub(super) fn parse(signature: &str) -> Result<Option<Self>> {
        fn ident(text: &str) -> Result<Ident> {
            syn::parse_str(text).map_err(|error| invalid(format!("invalid named parameter: {error}")))
        }
        let Some((parameters, result)) = signature.strip_prefix('(').and_then(|text| text.split_once(") -> "))
            else { return Ok(None) };
        if result == "ByteVec" {
            if let Some(input) = parameters.strip_suffix(": ByteVec") {
                return Ok(Some(Self::Move(ident(input)?)));
            }
        }
        if result == "Bool" {
            if let Some((output, input)) = parameters.strip_suffix(": Sequence<U8>")
                .and_then(|text| text.split_once(": \"&mut Allocation<U8>\", "))
            {
                return Ok(Some(Self::Append { output: ident(output)?, input: ident(input)? }));
            }
            let parameters = parameters.split(", ").collect::<Vec<_>>();
            if let [slice, offsets @ ..] = parameters.as_slice() {
                if let Some(slice) = slice.strip_suffix(": ByteSlice") {
                    if offsets.len() <= 2 && offsets.iter().all(|offset| offset.ends_with(": USize")) {
                        let mut names = vec![ident(slice)?];
                        for offset in offsets {
                            names.push(ident(offset.strip_suffix(": USize").expect("checked offsets"))?);
                        }
                        return Ok(Some(Self::Range(names)));
                    }
                }
            }
        }
        Ok(None)
    }

    pub(super) fn body(&self, block: &Block) -> Result<ScalarBody> {
        match self {
            Self::Move(input) => owned::moved(block, input),
            Self::Append { output, input } => owned::append(block, output, input),
            Self::Range(parameters) => range::project(block, parameters),
        }
    }
}
