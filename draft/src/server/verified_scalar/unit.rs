//! Shared closed wire profile. Only the authenticated channel may supply it.
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
#[path = "../bootstrap_callable_abi.rs"]
mod abi;

pub const PROFILE: &str = "verified-scalar/v2/linux-x86_64/portable/import-free/ticket242";
pub const COMPILER: &str = "6efa9576f5f6ed87c30d1c502cf2dcfdd7236d65b305af57d66b31629b890704";
pub fn pin(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|x| x.is_ascii_digit() || matches!(x, b'a'..=b'f'))
}
pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn width(sig: &str) -> Option<&'static str> {
    ["U8", "U64", "I32"]
        .into_iter()
        .find(|t| sig == format!("(left: {t}, right: {t}) -> {t}"))
}
pub fn abi(sig: &str) -> Option<[u8; 18]> {
    width(sig)?;
    abi::flow_abi(sig, true, true)
}

pub struct Member<'a> {
    pub name: &'a str,
    pub implementation: &'a str,
    pub contract: &'a str,
    pub signature: &'a str,
    pub body: &'a str,
    pub authority: &'a [u8],
}

fn field<'a>(bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
    let n = u16::from_le_bytes(bytes.get(..2)?.try_into().ok()?) as usize;
    let value = bytes.get(2..2 + n)?;
    *bytes = &bytes[2 + n..];
    Some(value)
}
fn text<'a>(bytes: &mut &'a [u8]) -> Option<&'a str> {
    std::str::from_utf8(field(bytes)?).ok()
}

pub fn parse(mut bytes: &[u8]) -> Option<Vec<Member<'_>>> {
    let package = text(&mut bytes)?;
    if package.is_empty() || text(&mut bytes)? != COMPILER {
        return None;
    }
    // Version, immutable restored snapshot, complete verification evidence.
    for _ in 0..3 {
        if !pin(text(&mut bytes)?) {
            return None;
        }
    }
    if text(&mut bytes)? != PROFILE {
        return None;
    }
    let [count @ 2..=4] = field(&mut bytes)? else {
        return None;
    };
    let mut members = Vec::new();
    let mut symbols = BTreeSet::new();
    while !bytes.is_empty() {
        if members.len() == 4 {
            return None;
        }
        let name = text(&mut bytes)?;
        let implementation = text(&mut bytes)?;
        let contract = text(&mut bytes)?;
        // Interface, signature and semantic body identities.
        for _ in 0..3 {
            if !pin(text(&mut bytes)?) {
                return None;
            }
        }
        let signature = text(&mut bytes)?;
        let named = text(&mut bytes)?;
        let body = text(&mut bytes)?;
        let authority = field(&mut bytes)?;
        if !name.starts_with(&format!("{package}."))
            || !pin(implementation)
            || !pin(contract)
            || !symbols.insert(implementation)
            || named != digest(body.as_bytes())
            || body.len() > 512
            || authority.first() != Some(&1)
            || abi(signature).is_none()
        {
            return None;
        }
        members.push(Member {
            name,
            implementation,
            contract,
            signature,
            body,
            authority,
        });
    }
    if members.len() != usize::from(*count)
        || members.windows(2).any(|pair| pair[0].name >= pair[1].name)
    {
        return None;
    }
    let mut calls = 0;
    for m in &members {
        if m.authority.len() == 1 {
            operands(m.body)?;
        } else {
            let ticket = &m.authority[1..];
            if ticket.len() != 242 || ticket[146..] != [0; 96] {
                return None;
            }
            let target = members
                .iter()
                .find(|t| t.implementation.as_bytes() == &ticket[..64])?;
            if target.authority.len() != 1
                || m.signature != target.signature
                || target.contract.as_bytes() != &ticket[64..128]
                || ticket[128..146] != abi(target.signature)?
                || m.body
                    != format!(
                        "{{ return call(\"{}\", \"{}\", right, left); }}",
                        target.implementation, target.contract
                    )
            {
                return None;
            }
            calls += 1;
        }
    }
    (calls == 1).then_some(members)
}

pub fn operands(body: &str) -> Option<(&str, &str)> {
    let expr = body
        .strip_prefix("{ if (left < right) { return ")?
        .strip_suffix("; }")?;
    let (yes, no) = expr.split_once("; } return ")?;
    if !matches!(yes, "left" | "right" | "(right - left)")
        || !matches!(no, "left" | "right" | "(left - right)")
    {
        return None;
    }
    Some((yes, no))
}
