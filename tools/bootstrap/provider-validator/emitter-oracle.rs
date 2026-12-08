fn main() -> std::io::Result<()> {
    use std::io::{Read, Write};

    check_frames();
    let mut frame = Vec::new();
    std::io::stdin().read_to_end(&mut frame)?;
    if !validate(&frame, 255) {
        std::process::exit(1);
    }
    let rust = emit(&frame, false, 255);
    assert!(!rust.is_empty());
    std::io::stdout().write_all(&rust)
}
