use std::io::{self, Write};

fn byte_length(bytes: &[u8]) -> usize {
    #[cfg(migrated)]
    return bytes.len();
    #[cfg(not(migrated))]
    return bytes.iter().count();
}

fn main() {
    let mut message: &[u8] = b"Hello, world!\n";
    let mut stdout = io::stdout().lock();
    while byte_length(message) != 0 {
        match stdout.write(&message[..byte_length(message)]) {
            Ok(0) => std::process::exit(1),
            Ok(written) => message = &message[written..],
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => std::process::exit(1),
        }
    }
    if stdout.flush().is_err() {
        std::process::exit(1);
    }
}
