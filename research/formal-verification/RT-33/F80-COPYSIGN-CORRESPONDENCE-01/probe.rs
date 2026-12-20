use llmlang_native::F80;
use std::io::{self, Read, Write};

fn from_word(word: [u8; 10]) -> F80 {
    // The pinned generated runtime declares F80 as a transparent [u8; 10].
    // The driver supplies only canonical encodings.
    unsafe { std::mem::transmute(word) }
}

fn main() -> io::Result<()> {
    let mut inputs = Vec::new();
    io::stdin().read_to_end(&mut inputs)?;
    let rows = inputs.chunks_exact(20);
    assert!(rows.remainder().is_empty());
    let mut output = io::BufWriter::new(io::stdout().lock());
    for pair in rows {
        let magnitude = from_word(pair[..10].try_into().unwrap());
        let sign = from_word(pair[10..].try_into().unwrap());
        let result = llmlang_native::SELECTED_EXPORT(magnitude, sign);
        let word: [u8; 10] = unsafe { std::mem::transmute(result) };
        output.write_all(&word)?;
    }
    output.flush()
}
