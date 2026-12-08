//! Host stdin adapter for the exact ADR-016 v22 lowerer projection.
//! Link the maintained LLMLang SHA-256 and the LLMLang rewriter at the call site.

use std::io::{self, Read};

const ROW_BYTES: usize = 91_675;
const ROW_DIGEST: [u8; 32] = *b"\xa8\x88\x81\x3c\xc0\xde\xc9\xab\x73\x94\x0e\x1f\xfa\xa3\xea\x95\x25\xea\x73\xe1\xc5\x2b\xdd\xd1\xbd\x78\x4b\x17\xe7\xad\xb5\x9e";
const PINS: [&[u8]; 6] = [
    b"project-launcher-projector",
    b"bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238",
    b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
    b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2",
    b"d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f",
    b"8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c",
];

/// Dispatch before the portable reader consumes stdin. The exact implementation
/// is reserved even when its other pins are wrong.
pub fn is_request(args: &[Vec<u8>]) -> bool {
    args.get(1).is_some_and(|implementation| implementation == PINS[1])
}

/// Read and authenticate the full frame before exposing any field to the
/// rewriter. The digest binds the canonical body and signature to the v22
/// snapshot selected by the upstream reader.
pub fn project(
    args: &[Vec<u8>],
    input: impl Read,
    sha256: impl FnOnce(&[u8], &mut [u8]) -> bool,
    lower: impl FnOnce(&[u8], &[u8]) -> Vec<u8>,
) -> io::Result<Option<Vec<u8>>> {
    if !args.iter().map(Vec::as_slice).eq(PINS) {
        return Ok(None);
    }
    let mut row = Vec::with_capacity(ROW_BYTES + 1);
    input.take((ROW_BYTES + 1) as u64).read_to_end(&mut row)?;
    if row.len() != ROW_BYTES {
        return Ok(None);
    }
    let mut digest = [0; 32];
    if !sha256(&row, &mut digest) || digest != ROW_DIGEST {
        return Ok(None);
    }
    let Some([_, body, _, _, _, _, _, signature]) = fields(&row) else {
        return Ok(None);
    };
    let output = lower(body, signature);
    Ok((!output.is_empty()).then_some(output))
}

fn fields(mut row: &[u8]) -> Option<[&[u8]; 8]> {
    let mut fields: [&[u8]; 8] = Default::default();
    for field in &mut fields {
        let (length, tail) = row.split_at_checked(4)?;
        let length = u32::from_le_bytes(length.try_into().ok()?) as usize;
        (*field, row) = tail.split_at_checked(length)?;
    }
    row.is_empty().then_some(fields)
}
