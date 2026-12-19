//! Named reconstruction for the compiler's exact link join.
use super::source_rewrite::{bytes, table};
use crate::{canonical_ast::link_join::LinkJoin, invalid, Result};
use std::collections::BTreeMap;

pub(super) const SOURCE: &str = r#"{
    if slice::len(__links) != 256 || &__links[..64] == &__links[128..192] {
        return stdlib::to_vec(b"");
    }
    for &__byte in __links {
        match __byte {
            b'0'..=b'9' | b'a'..=b'f' => (),
            _ => return stdlib::to_vec(b""),
        }
    }

    let __tokens = [__join_tokens];
    let __length = slice::len(__input);
    let mut __at: USize = 0;
    for &__expected in &__tokens {
        __at = if __expected == b"<offset implementation>" {
            call("__quoted", "__scan_contract", __input, __at, &__links[..64])
        } else if __expected == b"<offset contract>" {
            call("__quoted", "__scan_contract", __input, __at, &__links[64..128])
        } else if __expected == b"<read implementation>" {
            call("__quoted", "__scan_contract", __input, __at, &__links[128..192])
        } else if __expected == b"<read contract>" {
            call("__quoted", "__scan_contract", __input, __at, &__links[192..256])
        } else {
            call("__scanner", "__scan_contract", __input, __at, __expected)
        };
        if __at > __length {
            return stdlib::to_vec(b"");
        }
    }
    if __at != __length {
        return stdlib::to_vec(b"");
    }

    let mut __offset_name = stdlib::to_vec(b"pinned_");
    stdlib::extend_from_slice(__offset_name, &__links[..64]);
    stdlib::extend_from_slice(__offset_name, b"_");
    stdlib::extend_from_slice(__offset_name, &__links[64..128]);
    let mut __read_name = stdlib::to_vec(b"pinned_");
    stdlib::extend_from_slice(__read_name, &__links[128..192]);
    stdlib::extend_from_slice(__read_name, b"_");
    stdlib::extend_from_slice(__read_name, &__links[192..256]);

    let mut __output = stdlib::to_vec(b"__join_chunk_0");
    stdlib::extend_from_slice(__output, &__offset_name[..]);
    stdlib::extend_from_slice(__output, b"__join_chunk_1");
    stdlib::extend_from_slice(__output, &__read_name[..]);
    stdlib::extend_from_slice(__output, b"__join_chunk_2");
    stdlib::extend_from_slice(__output, &__read_name[..]);
    stdlib::extend_from_slice(__output, b"__join_chunk_3");
    __output
}"#;

pub(super) const CHUNKS: [&str; 4] = [
    "__join_chunk_0",
    "__join_chunk_1",
    "__join_chunk_2",
    "__join_chunk_3",
];

pub(super) fn data(fields: &BTreeMap<String, String>) -> Result<LinkJoin> {
    let tokens = table(
        fields["__join_tokens"]
            .parse()
            .map_err(|_| invalid("invalid link-join token table"))?,
    )?;
    let chunks = CHUNKS
        .iter()
        .map(|chunk| bytes(&fields[*chunk]))
        .collect::<Result<Vec<_>>>()?
        .try_into()
        .map_err(|_| invalid("expected four link-join source chunks"))?;
    Ok(LinkJoin { tokens, chunks })
}
