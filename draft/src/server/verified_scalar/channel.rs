//! Linux-only, single-use private channel for the separately linked hosted adapter.
//! No pathname or credential supplied by the MCP client is consulted.
use rustix::net::{self, sockopt, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendFlags};
use sha2::{Digest, Sha256};
use std::io::{self, IoSliceMut, Read};

pub const LIMIT: usize = 32 * 1024;
pub const MAGIC: &[u8] = b"llmlang-verified-scalar/v2\0linux-x86_64\0";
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
    let packet = credential_packet(&socket, peer, LIMIT)?;
    if !trusted() {
        return None;
    }
    let unit = packet
        .strip_prefix(&nonce)?
        .strip_prefix(MAGIC)?
        .strip_prefix(&executable("/proc/self/exe").ok()?)?;
    let (claimed, unit) = unit.split_at_checked(32)?;
    (claimed == &Sha256::digest(unit)[..]).then(|| unit.to_vec())
}

pub fn challenge(server: &std::os::unix::net::UnixDatagram, pid: u32) -> Option<[u8; 32]> {
    let mut peer = sockopt::get_socket_peercred(server).ok()?;
    peer.pid = rustix::process::Pid::from_raw(i32::try_from(pid).ok()?)?;
    credential_packet(server, peer, 32)?.try_into().ok()
}

fn credential_packet(
    socket: &impl std::os::fd::AsFd,
    peer: net::UCred,
    limit: usize,
) -> Option<Vec<u8>> {
    let mut space = [0; rustix::cmsg_space!(ScmCredentials(1))];
    let mut ancillary = RecvAncillaryBuffer::new(&mut space);
    let mut packet = vec![0; limit];
    let received = net::recvmsg(
        socket,
        &mut [IoSliceMut::new(&mut packet)],
        &mut ancillary,
        RecvFlags::CMSG_CLOEXEC,
    )
    .ok()?;
    if received.bytes > limit || !(received.flags - RecvFlags::CMSG_CLOEXEC).is_empty() {
        return None;
    }
    let mut control = ancillary.drain();
    if !matches!(control.next(), Some(RecvAncillaryMessage::ScmCredentials(id)) if id == peer)
        || control.next().is_some()
    {
        return None;
    }
    packet.truncate(received.bytes);
    Some(packet)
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
        // A sibling can hold a copy of the creator's socket but is a different sender.
        if let Some(message) = std::env::var_os("LLMLANG_CHANNEL_DELEGATE") {
            let message: Vec<u8> = message
                .to_str()
                .unwrap()
                .split(',')
                .map(|s| s.parse().unwrap())
                .collect();
            assert_eq!(
                net::send(io::stdin(), &message, SendFlags::empty()).unwrap(),
                message.len()
            );
            return;
        }
        let pin = executable("/proc/self/exe").unwrap();
        if let Ok(case) = std::env::var("LLMLANG_CHANNEL_TEST") {
            let bytes = receive(if case == "host" { [0; 32] } else { pin });
            assert_eq!(bytes, (case == "ok").then(|| b"example".to_vec()));
            return;
        }
        for case in ["ok", "host", "stage", "nonce", "digest", "size", "delegate"] {
            let (server, worker) = UnixDatagram::pair().unwrap();
            server
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            worker
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let mut child = Command::new("/proc/self/exe")
                .args(["--exact", std::thread::current().name().unwrap()])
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
                message.extend(Sha256::digest(b"example"));
                if case == "digest" {
                    *message.last_mut().unwrap() ^= 1;
                }
                message.extend(b"example");
                if case == "size" {
                    message.resize(LIMIT + 1, 0);
                }
                if case == "delegate" {
                    let status = Command::new("/proc/self/exe")
                        .args(["--exact", std::thread::current().name().unwrap()])
                        .stdin(OwnedFd::from(server))
                        .env(
                            "LLMLANG_CHANNEL_DELEGATE",
                            message
                                .iter()
                                .map(u8::to_string)
                                .collect::<Vec<_>>()
                                .join(","),
                        )
                        .status()
                        .unwrap();
                    assert!(status.success());
                } else {
                    server.send(&message).unwrap();
                }
            }
            assert!(child.wait().unwrap().success(), "{case}");
        }
    }

    #[test]
    fn challenge_requires_actual_sender_and_exact_datagram() {
        let (host, sender) = UnixDatagram::pair().unwrap();
        sockopt::set_socket_passcred(&host, true).unwrap();
        let pid = std::process::id();
        for (len, expected, accepted) in [
            (32, pid, true),
            (32, pid + 1, false),
            (33, pid, false),
            (31, pid, false),
        ] {
            sender.send(&vec![42; len]).unwrap();
            assert_eq!(challenge(&host, expected), accepted.then_some([42; 32]));
        }
    }
}
