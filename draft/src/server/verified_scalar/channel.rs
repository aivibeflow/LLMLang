//! Linux-only, single-use private channel for the separately linked hosted adapter.
//! No pathname or credential supplied by the MCP client is consulted.
use rustix::net::{self, sockopt, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendFlags};
use sha2::{Digest, Sha256};
use std::io::{self, IoSliceMut, Read};

pub const LIMIT: usize = 32 * 1024;
pub const MAGIC: &[u8] = b"llmlang-verified-scalar/v1\0linux-x86_64\0";
pub const SELECTOR: &str = "--verified-scalar-session";

pub fn executable(path: &str) -> io::Result<[u8; 32]> {
    let mut hash = Sha256::new();
    io::copy(&mut std::fs::File::open(path)?, &mut hash)?;
    Ok(hash.finalize().into())
}

// The frozen compiler never trusts stdin as a byte stream. SO_PEERCRED
// identifies the socketpair creator, SCM_CREDENTIALS the actual sender.
// Check the live parent's executable around a fresh challenge to exclude
// preloaded packets, descriptor delegation and stale service invocations.
pub fn receive(host: [u8; 32]) -> Option<Vec<u8>> {
    let socket = io::stdin();
    let peer = sockopt::get_socket_peercred(&socket).ok()?;
    let trusted = || {
        Some(peer.pid) == rustix::process::getppid()
            && peer.uid == rustix::process::getuid()
            && executable(&format!("/proc/{}/exe", peer.pid.as_raw_nonzero())).ok() == Some(host)
    };
    if !trusted() {
        return None;
    }
    sockopt::set_socket_passcred(&socket, true).ok()?;
    let mut nonce = [0; 32];
    std::fs::File::open("/dev/urandom")
        .ok()?
        .read_exact(&mut nonce)
        .ok()?;
    if net::send(&socket, &nonce, SendFlags::empty()).ok()? != nonce.len() {
        return None;
    }
    let mut space = [0; rustix::cmsg_space!(ScmCredentials(1))];
    let mut ancillary = RecvAncillaryBuffer::new(&mut space);
    let mut packet = vec![0; LIMIT + 1];
    let received = net::recvmsg(
        &socket,
        &mut [IoSliceMut::new(&mut packet)],
        &mut ancillary,
        RecvFlags::CMSG_CLOEXEC,
    )
    .ok()?;
    if received.bytes > LIMIT || !(received.flags - RecvFlags::CMSG_CLOEXEC).is_empty() {
        return None;
    }
    let mut control = ancillary.drain();
    if !matches!(control.next(), Some(RecvAncillaryMessage::ScmCredentials(id)) if id == peer)
        || control.next().is_some()
        || !trusted()
    {
        return None;
    }
    packet.truncate(received.bytes);
    let unit = packet
        .strip_prefix(&nonce)?
        .strip_prefix(MAGIC)?
        .strip_prefix(&executable("/proc/self/exe").ok()?)?;
    Some(unit.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        os::{fd::OwnedFd, unix::net::UnixDatagram},
        process::Command,
        time::Duration,
    };

    #[test]
    fn channel() {
        let pin = executable("/proc/self/exe").unwrap();
        if let Ok(case) = std::env::var("LLMLANG_CHANNEL_TEST") {
            let bytes = receive(if case == "host" { [0; 32] } else { pin });
            assert_eq!(bytes, (case == "ok").then(|| b"example".to_vec()));
            return;
        }
        for case in ["ok", "host", "stage", "nonce", "size"] {
            let (server, worker) = UnixDatagram::pair().unwrap();
            server
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            worker
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let mut child = Command::new("/proc/self/exe")
                .arg("channel")
                .env("LLMLANG_CHANNEL_TEST", case)
                .stdin(OwnedFd::from(worker))
                .spawn()
                .unwrap();
            if case != "host" {
                let mut challenge = [0; 32];
                assert_eq!(server.recv(&mut challenge).unwrap(), 32);
                if case == "nonce" {
                    challenge[0] ^= 1;
                }
                let mut message = challenge.to_vec();
                message.extend(MAGIC);
                message.extend(if case == "stage" { [0; 32] } else { pin });
                message.extend(b"example");
                if case == "size" {
                    message.resize(LIMIT + 1, 0);
                }
                server.send(&message).unwrap();
            }
            assert!(child.wait().unwrap().success(), "{case}");
        }
    }
}
