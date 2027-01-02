use std::ffi::{c_char, CString};

extern "C" {
    fn fixture_revision() -> u32;
    fn fixture_probe() -> i32;
    fn fixture_emit(request: u32, fixture: *const c_char, token: u16,
                    packet: *mut u8, length: usize) -> i32;
    fn fixture_settle(token: u16) -> i32;
}

enum Outcome {
    Released,
    Denied,
    Deferred(u16),
    Opaque([u8; 5]),
}

fn decode(input: &[u8], current: bool) -> Result<Outcome, &'static str> {
    let bytes: [u8; 5] = input.try_into().map_err(|_| "invalid_width")?;
    if bytes[1] > 1 {
        return Err("invalid_flags");
    }
    match bytes {
        [1, 0, 0, 0, 0] => Ok(Outcome::Released),
        [2, 0, 7, 0, 0] => Ok(Outcome::Denied),
        [1 | 2, ..] => Err("invalid_known_shape"),
        [3, 1, 9, low, high] if current && (low != 0 || high != 0) =>
            Ok(Outcome::Deferred(u16::from_le_bytes([low, high]))),
        [3, ..] if current => Err("invalid_known_shape"),
        other => Ok(Outcome::Opaque(other)),
    }
}

fn decide(value: Result<Outcome, &'static str>, policy: &str,
          forwarded: &mut Option<[u8; 5]>, settlement: &mut i32,
          settled_token: &mut u16) -> &'static str {
    match value {
        Ok(Outcome::Released) => "released",
        Ok(Outcome::Denied) => "denied",
        Ok(Outcome::Deferred(token)) => {
            *settled_token = token;
            *settlement = unsafe { fixture_settle(token) };
            match *settlement {
                0 => "settled_deferred",
                6 => "wrong_token",
                _ => "settlement_refused",
            }
        }
        Ok(Outcome::Opaque(packet)) if policy == "relay" => {
            *forwarded = Some(packet);
            "opaque_relay"
        }
        Ok(Outcome::Opaque(packet)) if policy == "handoff" => {
            *forwarded = Some(packet);
            decide(decode(&packet, true), "current", forwarded, settlement, settled_token)
        }
        Ok(Outcome::Opaque(_)) if policy == "collapse" => "fallback_denied",
        Ok(Outcome::Opaque(_)) => "unsupported_tag",
        Err(reason) => reason,
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let [_, path, request, input_token, transport, policy] = args.as_slice() else {
        panic!("expected fixture path, request, token, transport and policy");
    };
    let token = input_token.parse::<u16>().unwrap();
    let mode = match request.as_str() {
        "released" => 0,
        "denied" => 1,
        "defer" => 2,
        _ => panic!("unexpected request"),
    };
    let path = CString::new(path.as_bytes()).unwrap();
    let mut original = [0_u8; 5];
    let emit = unsafe { fixture_emit(mode, path.as_ptr(), token, original.as_mut_ptr(), 5) };
    assert_eq!(emit, 0);
    let before = unsafe { fixture_probe() };
    let mut received = original;
    let mut length = 5;
    match transport.as_str() {
        "identity" => {}
        "truncated" => length = 4,
        "replace_denied" => received = [2, 0, 7, 0, 0],
        "flip_token" => received[4] ^= 1,
        "next_tag" => received[0] = 4,
        "reserved_flag" => received[1] = 128,
        _ => panic!("unexpected transport"),
    };
    let actual = &received[..length];
    let mut forwarded = None;
    let mut settlement = -1;
    let mut settled_token = 0;
    let result = decide(decode(actual, policy == "current"), policy,
                        &mut forwarded, &mut settlement, &mut settled_token);
    let after = unsafe { fixture_probe() };
    let cleanup = if after == 1 { unsafe { fixture_settle(token) } } else { -1 };
    let recovered = unsafe { fixture_probe() };
    assert!(before >= 0 && after >= 0 && recovered == 0);

    let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
    let mut matches: Vec<_> = maps.lines()
        .filter_map(|line| line.split_whitespace().nth(5))
        .filter(|name| name.ends_with("/libowned_wire_fixture.so"))
        .collect();
    matches.sort_unstable();
    matches.dedup();
    let [loaded] = matches.as_slice() else {
        panic!("expected exactly one selected shared provider");
    };
    println!(concat!("provider={}\nloaded={}\noriginal={}\nreceived={}\nforwarded={}\nresult={}\n",
                     "settlement={}\nsettled_token={}\nowner_before={}\nowner_after={}\n",
                     "cleanup={}\nowner_after_recovery={}"),
             unsafe { fixture_revision() }, loaded, hex(&original), hex(actual),
             forwarded.as_ref().map(|value| hex(value)).unwrap_or("-".into()), result,
             settlement, settled_token, before, after, cleanup, recovered);
}
