// Read-only bootstrap bundle admission. This module is also linked into the
// compiler executable. It has no source emitter or package rewriter.
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::{ffi::OsStrExt, fs::OpenOptionsExt};
use std::path::Path;

#[path = "bootstrap_callable_abi.rs"] mod callable_abi;
use callable_abi::CallablePrototype;
#[cfg(test)]
use callable_abi::Type;
include!("bootstrap_package_member.rs");

pub(super) struct FilePin {
    pub(super) path: &'static str,
    pub(super) size: u64,
    pub(super) digest: [u8; 32],
}

// Keep the joined name under the supported small pathname bound.
const PATH_BYTES: usize = 384;
pub(super) const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

pub(super) enum Action {
    Exit(i32),
    Lower(Vec<Vec<u8>>),
}

pub(super) fn stock_arguments(args: impl Iterator<Item = OsString>) -> Result<Vec<Vec<u8>>, i32> {
    use std::os::unix::ffi::OsStringExt;
    let mut values = Vec::new();
    for arg in args {
        values.try_reserve(1).map_err(|_| 2)?;
        values.push(arg.into_vec());
    }
    Ok(values)
}

pub(super) fn check_arguments(
    args: &mut std::iter::Peekable<impl Iterator<Item = OsString>>,
    version: &str,
    files: &[FilePin],
    members: &[MemberPin],
    function_dump: &str,
    signature_dump: &str,
    callable_route: Option<&[u8]>,
    flow: bool,
    vector: bool,
    owner: bool,
) -> Option<Action> {
    let single_argument = args.size_hint() == (1, Some(1));
    let selector = args.peek()?.as_bytes();
    if callable_route == Some(selector) {
        return Some(Action::Exit(1));
    }
    let (member_mode, typed, emit) = match selector {
        b"--check-package" => (false, false, false),
        b"--check-package-member" => (true, false, false),
        b"--check-package-callable" => (true, true, false),
        b"--emit-package-callable" if callable_route.is_some() => (true, true, true),
        _ if flow && single_argument && !selector.starts_with(b"-") => {
            // Retain the standard stock command. The one-argument package
            // invocation is otherwise admitted against this binary's exact seal.
            if selector == b"project-call" || selector.starts_with(b"project-") { return None; }
            let directory = args.next()?;
            let root = directory.as_bytes();
            return Some(compile_members(root, files, members, function_dump, signature_dump, callable_route)
                .unwrap_or_else(Action::Exit));
        }
        _ => return None,
    };
    let refused = Some(Action::Exit(1));
    args.next();
    let (Some(directory), Some(supplied)) = (args.next(), args.next()) else {
        return refused;
    };
    let root = directory.as_bytes();
    if supplied != version || root.is_empty() {
        return refused;
    }
    let member = if member_mode {
        let (Some(name), Some(implementation), Some(scope)) =
            (args.next(), args.next(), args.next())
        else {
            return refused;
        };
        let requested = match scope.as_bytes() {
            b"portable" => ["", ""],
            b"linux-x86_64" => ["x86_64", "linux"],
            _ => return refused,
        };
        let Some(member) = members.iter().find(|member| {
            name == member.name
                && implementation == member.identity[0]
                && member.identity[4..] == requested
        }) else {
            return refused;
        };
        Some(member)
    } else {
        None
    };
    if args.next().is_some() || files.iter().any(|pin| check_file(root, pin).is_err()) {
        return refused;
    }
    Some(match member {
        Some(pin) => admit_member(
            root,
            pin,
            function_dump,
            signature_dump,
            typed,
            flow,
            owner,
            |prototype, named| {
                if let Some(route) = callable_route.filter(|_| emit) {
                    callable_arguments(route, pin, prototype, named, flow, vector).map(Action::Lower)
                } else {
                    Ok(Action::Exit(0))
                }
            },
        )
        .unwrap_or_else(Action::Exit),
        None => Action::Exit(0),
    })
}

// Admit the exact whole bundle before the LLMLang branch can write. The
// per-record budget and the aggregate budget both guard allocation size.
fn compile_members(
    root: &[u8],
    files: &[FilePin],
    members: &[MemberPin],
    function_dump: &str,
    signature_dump: &str,
    route: Option<&[u8]>,
) -> Result<Action, i32> {
    const MAX_SOURCE_BYTES: usize = 1 << 20;
    let route = route.ok_or(1)?;
    if root.is_empty() || members.is_empty() || members.len() > 64
        || files.iter().any(|pin| check_file(root, pin).is_err())
    {
        return Err(1);
    }
    let mut args = Vec::new();
    args.try_reserve_exact(1 + members.len() * 4).map_err(|_| 2)?;
    append_field(&mut args, route)?;
    let mut remaining = MAX_SOURCE_BYTES;
    for member in members {
        admit_member(root, member, function_dump, signature_dump, false, true, false, |prototype, named| {
            let fields = [member.identity[0].as_bytes(), prototype, named, member.authority];
            for field in fields {
                remaining = remaining.checked_sub(field.len()).ok_or(1)?;
                append_field(&mut args, field)?;
            }
            Ok(())
        })?;
    }
    Ok(Action::Lower(args))
}

fn append_field(args: &mut Vec<Vec<u8>>, field: &[u8]) -> Result<(), i32> {
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(field.len()).map_err(|_| 2)?;
    bytes.extend_from_slice(field);
    args.push(bytes);
    Ok(())
}

// Transport only. Source tokens, validation of body syntax, and emission
// belong to the selected named launcher.
fn callable_arguments(
    route: &[u8],
    pin: &MemberPin,
    prototype: &[u8],
    named: &[u8],
    flow: bool,
    vector: bool,
) -> Result<Vec<Vec<u8>>, i32> {
    let (limit, authority_limit) = if vector { (262144, 1 + 242 * 64) }
        else if flow { (8192, 146 * 64) } else { (512, 146 * 64) };
    if prototype.len() > 512 || named.len() > limit || pin.authority.len() > authority_limit {
        return Err(1);
    }
    let fields = [route, pin.identity[0].as_bytes(), prototype, named, pin.authority];
    let fields = &fields[..if flow { 5 } else { 4 }];
    let mut args = Vec::new();
    args.try_reserve_exact(fields.len()).map_err(|_| 2)?;
    for &field in fields {
        append_field(&mut args, field)?;
    }
    Ok(args)
}

fn refused() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn open_member(root: &[u8], name_part: &str) -> io::Result<File> {
    let mut name = [0; PATH_BYTES];
    let end = root
        .len()
        .checked_add(1 + name_part.len())
        .ok_or_else(refused)?;
    if end >= name.len() {
        return Err(refused());
    }
    name[..root.len()].copy_from_slice(root);
    name[root.len()] = b'/';
    name[root.len() + 1..end].copy_from_slice(name_part.as_bytes());
    let path = Path::new(OsStr::from_bytes(&name[..end]));
    if !fs::symlink_metadata(path)?.file_type().is_file() {
        return Err(refused());
    }
    // Linux O_NOFOLLOW and O_NONBLOCK. The first refuses a final-component
    // symlink substitution and the second avoids waiting on a substituted FIFO.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(0o400000 | 0o4000)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(refused());
    }
    Ok(file)
}

fn check_file(root: &[u8], pin: &FilePin) -> io::Result<()> {
    if pin.size > MAX_FILE_BYTES {
        return Err(refused());
    }
    let file = open_member(root, pin.path)?;
    let meta = file.metadata()?;
    if meta.len() != pin.size || hash_exact(file, pin.size)? != pin.digest {
        return Err(refused());
    }
    Ok(())
}

fn hash_exact(mut reader: impl Read, mut remaining: u64) -> io::Result<[u8; 32]> {
    let size = remaining;
    let mut buffer = [0; 64];
    let mut state = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    while remaining >= 64 {
        reader.read_exact(&mut buffer)?;
        compress(&mut state, &buffer);
        remaining -= 64;
    }
    buffer.fill(0);
    reader.read_exact(&mut buffer[..remaining as usize])?;
    loop {
        match reader.read(&mut [0]) {
            Ok(0) => break,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
            Ok(_) => return Err(refused()),
        }
    }
    buffer[remaining as usize] = 0x80;
    if remaining >= 56 {
        compress(&mut state, &buffer);
        buffer.fill(0);
    }
    buffer[56..].copy_from_slice(&(size * 8).to_be_bytes());
    compress(&mut state, &buffer);
    let mut digest = [0; 32];
    for (word, bytes) in state.into_iter().zip(digest.chunks_exact_mut(4)) {
        bytes.copy_from_slice(&word.to_be_bytes());
    }
    Ok(digest)
}

// FIPS 180-4 SHA-256 compression. Only the package-admission transport uses
// this implementation. The server derives its pinned digests through sha2.
fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
    const ROUND: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut schedule = [0u32; 64];
    for (word, bytes) in schedule.iter_mut().zip(block.chunks_exact(4)) {
        *word = u32::from_be_bytes(bytes.try_into().expect("four-byte word"));
    }
    for i in 16..64 {
        let a = schedule[i - 15];
        let b = schedule[i - 2];
        let low = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
        let high = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
        schedule[i] = high
            .wrapping_add(schedule[i - 7])
            .wrapping_add(low)
            .wrapping_add(schedule[i - 16]);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for (key, word) in ROUND.into_iter().zip(schedule) {
        let sigma_e = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let choice = (e & f) ^ (!e & g);
        let next = h
            .wrapping_add(sigma_e)
            .wrapping_add(choice)
            .wrapping_add(key)
            .wrapping_add(word);
        let sigma_a = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let majority = (a & b) ^ (a & c) ^ (b & c);
        [a, b, c, d, e, f, g, h] = [
            next.wrapping_add(sigma_a).wrapping_add(majority),
            a,
            b,
            c,
            d.wrapping_add(next),
            e,
            f,
            g,
        ];
    }
    for (word, next) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *word = word.wrapping_add(next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn checked_callable_prototype_preserves_names_and_owner_types() {
        let scalar = CallablePrototype::read("(length: I32, capacity: I32) -> I32").unwrap();
        assert_eq!(
            scalar.parameters[..2],
            [Some(("length", Type::I32)), Some(("capacity", Type::I32))]
        );
        assert_eq!(scalar.result, Type::I32);
        let owner = CallablePrototype::read("(values: Allocation<U8>) -> ByteVec").unwrap();
        assert_eq!(owner.parameters[0], Some(("values", Type::OwnedAllocation)));
        assert_eq!(owner.result, Type::OwnedBytes);
        for rejected in [
            "(x: I32, x: I32) -> I32",
            "(args: LaunchArgs) -> ExitStatus",
            r#"(x: I32) -> {"result":["I32","U8"]}"#,
            "(x: I32) -> I32 trailing",
        ] {
            assert!(CallablePrototype::read(rejected).is_none(), "{rejected}");
        }
    }

    #[test]
    fn package_hash_matches_sha2_and_refuses_short_or_long_reads() {
        let bytes = (0..=255).cycle().take(1024).collect::<Vec<u8>>();
        for len in 0..=bytes.len() {
            let digest: [u8; 32] = Sha256::digest(&bytes[..len]).into();
            assert_eq!(hash_exact(&bytes[..len], len as u64).unwrap(), digest);
        }
        assert!(hash_exact(bytes.as_slice(), 1023).is_err());
        assert!(hash_exact(bytes.as_slice(), 1025).is_err());
    }
}
