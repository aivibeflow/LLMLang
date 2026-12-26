//! Linked once beside the original compiler entry by the trusted installer.
//! Never modify a compiler-owned body or make the internal selector public.
mod channel;
mod unit;

pub fn launch() -> Option<i32> {
    let packet = channel::receive(ISSUER)?;
    let members = unit::parse(&packet)?;
    let mut fields = vec![b"--internal-bootstrap-callable-v1".to_vec()];
    for member in members {
        fields.extend([
            member.implementation.as_bytes().to_vec(),
            member.signature.as_bytes().to_vec(),
            member.body.as_bytes().to_vec(),
            member.authority.to_vec(),
        ]);
    }
    Some(super::llmlang_main(fields))
}
const ISSUER: [u8; 32] = super::VERIFIED_HOST;

pub fn selected() -> bool {
    std::env::args_os()
        .skip(1)
        .eq([std::ffi::OsStr::new(channel::SELECTOR)])
}
