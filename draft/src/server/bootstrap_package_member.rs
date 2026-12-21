// Narrow read-only decoder for admitted SPG callable records.
use std::io::{Seek, SeekFrom};

pub(super) struct RecordPin {
    pub(super) offset: u64,
    pub(super) size: usize,
    pub(super) digest: [u8; 32],
}

pub(super) struct MemberPin {
    pub(super) name: &'static str,
    // Implementation, signature, body, contract, architecture and OS.
    pub(super) identity: [&'static str; 6],
    pub(super) named_digest: [u8; 32],
    pub(super) signature_text: &'static str,
    pub(super) function: RecordPin,
    pub(super) signature: RecordPin,
    pub(super) authority: &'static [u8],
}

const FRAME_HEADER: usize = 40;
const MAX_RECORD: usize = 1 << 20;
const MAX_BLOCK: usize = MAX_RECORD + MAX_RECORD / 255 + 16;
const ARCHIVE_MAGIC: &[u8; 8] = b"LLSPG\x0b\r\n";


fn admit_member<T>(
    root: &[u8],
    pin: &MemberPin,
    function_dump: &str,
    signature_dump: &str,
    require_prototype: bool,
    flow: bool,
    owner: bool,
    receive: impl FnOnce(&[u8], &[u8]) -> Result<T, i32>,
) -> Result<T, i32> {
    let function = read_record(root, function_dump, &pin.function)?;
    let signature = read_record(root, signature_dump, &pin.signature)?;
    let decode = || {
        let actual = strings::<8>(&function)?;
        for (index, wanted) in [0, 1, 3, 4, 5, 6].into_iter().zip(pin.identity) {
            if actual[index].unwrap_or_default() != wanted.as_bytes() {
                return None;
            }
        }
        let named = strings::<10>(actual[7]?)?[1]?;
        let declared = strings::<2>(&signature)?;
        if named.is_empty()
            || declared[0]? != pin.identity[1].as_bytes()
            || declared[1]? != pin.signature_text.as_bytes()
            || hash_exact(named, named.len() as u64).ok()? != pin.named_digest
        {
            return None;
        }
        // The hosted ABI ticket is issued only after ordinary publication
        // checks have tied this exact declared prototype to the linked body.
        if require_prototype && !matches!(pin.authority.first(), Some(2 | 3)) {
            let text = std::str::from_utf8(declared[1]?).ok()?;
            if flow { CallablePrototype::read_profile(text, true, owner)?; } else { CallablePrototype::read(text)?; }
        }
        Some((declared[1]?, named))
    };
    let (prototype, named) = decode().ok_or(1)?;
    receive(prototype, named)
}

fn read_record(root: &[u8], name: &str, pin: &RecordPin) -> Result<Vec<u8>, i32> {
    if !(FRAME_HEADER..=FRAME_HEADER + MAX_BLOCK).contains(&pin.size)
        || pin.offset < ARCHIVE_MAGIC.len() as u64
    {
        return Err(1);
    }
    let mut input = open_member(root, name).map_err(|_| 1)?;
    let mut magic = [0; ARCHIVE_MAGIC.len()];
    input.read_exact(&mut magic).map_err(|_| 1)?;
    if &magic != ARCHIVE_MAGIC {
        return Err(1);
    }
    input.seek(SeekFrom::Start(pin.offset)).map_err(|_| 1)?;
    let mut frame = Vec::new();
    frame.try_reserve_exact(pin.size).map_err(|_| 2)?;
    frame.resize(pin.size, 0);
    input.read_exact(&mut frame).map_err(|_| 1)?;
    if hash_exact(frame.as_slice(), pin.size as u64).map_err(|_| 1)? != pin.digest {
        return Err(1);
    }
    let compressed = u32::from_le_bytes(frame[..4].try_into().unwrap()) as usize;
    let size = u32::from_le_bytes(frame[4..8].try_into().unwrap()) as usize;
    if compressed != frame.len() - FRAME_HEADER || !(1..=MAX_RECORD).contains(&size) {
        return Err(1);
    }
    let mut raw = Vec::new();
    raw.try_reserve_exact(size).map_err(|_| 2)?;
    raw.resize(size, 0);
    expand(&frame[FRAME_HEADER..], &mut raw).ok_or(1)?;
    Ok(raw)
}

fn lz4_length(start: usize, input: &mut &[u8]) -> Option<usize> {
    if start != 15 {
        return Some(start);
    }
    let mut total = start;
    loop {
        let (&byte, rest) = input.split_first()?;
        *input = rest;
        total = total.checked_add(usize::from(byte))?;
        if byte != 255 {
            return Some(total);
        }
    }
}

fn expand(mut input: &[u8], output: &mut [u8]) -> Option<()> {
    let mut position = 0usize;
    let output_len = output.len();
    while let Some((&token, rest)) = input.split_first() {
        input = rest;
        let literal = lz4_length(usize::from(token >> 4), &mut input)?;
        let next = position.checked_add(literal)?;
        output
            .get_mut(position..next)?
            .copy_from_slice(input.get(..literal)?);
        input = &input[literal..];
        position = next;
        if input.is_empty() {
            return (position == output_len).then_some(());
        }
        let distance = usize::from(u16::from_le_bytes(input.get(..2)?.try_into().ok()?));
        input = &input[2..];
        if distance == 0 || distance > position {
            return None;
        }
        let repeat = lz4_length(usize::from(token & 15), &mut input)?.checked_add(4)?;
        let end = position.checked_add(repeat)?;
        if end > output_len {
            return None;
        }
        while position < end {
            output[position] = output[position - distance];
            position += 1;
        }
    }
    None
}

fn varint(input: &mut &[u8]) -> Option<u64> {
    let mut number = 0u64;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = input.split_first()?;
        *input = rest;
        if shift == 63 && byte > 1 {
            return None;
        }
        number |= u64::from(byte & 127) << shift;
        if byte < 128 {
            return (shift == 0 || byte != 0).then_some(number);
        }
    }
    None
}

// Current semantic function, canonical text and signature records use
// length-delimited fields, with a varint for the canonical text version.
// Skip opaque submessages so the decoder never normalizes named text.
fn strings<const N: usize>(mut input: &[u8]) -> Option<[Option<&[u8]>; N]> {
    let mut fields = [None; N];
    while !input.is_empty() {
        let key = varint(&mut input)?;
        let tag = usize::try_from(key >> 3).ok()?.checked_sub(1)?;
        match key & 7 {
            0 => {
                varint(&mut input)?;
            }
            2 => {
                let length = usize::try_from(varint(&mut input)?).ok()?;
                let field = fields.get_mut(tag)?;
                // CanonicalFunctionText includes repeated opaque references.
                // Only its named body is consumed, and the parent frame is pinned.
                *field = Some(input.get(..length)?);
                input = &input[length..];
            }
            _ => return None,
        }
    }
    Some(fields)
}
