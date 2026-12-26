// Grammar-level test only. Symbolic representatives are never submitted to
// a compiler image or accepted as verification evidence by the server.
fn rule(packet: &[u8], expected: &[u8], lexical: &[u8], caller: usize) {
    let members = unit::parse(packet).unwrap();
    assert_eq!(members.len(), 2);
    let mut args = vec![b"--internal-bootstrap-callable-v1".to_vec()];
    for m in &members {
        args.extend(
            [
                m.implementation.as_bytes(),
                m.signature.as_bytes(),
                m.body.as_bytes(),
                m.authority,
            ]
            .map(Vec::from),
        );
        // Recompute the named checksum on every truncated body, so the
        // grammar check must reject even when the checksum agrees.
        for cut in 0..m.body.len() {
            let prefix = &m.body.as_bytes()[..cut];
            let at = m.body.as_ptr() as usize - packet.as_ptr() as usize;
            let mut edited = packet[..at - 66 - 2].to_vec();
            edited.extend(64u16.to_le_bytes());
            edited.extend(unit::digest(prefix).bytes());
            edited.extend((cut as u16).to_le_bytes());
            edited.extend(prefix);
            edited.extend(&packet[at + m.body.len()..]);
            assert!(unit::parse(&edited).is_none());
        }
    }
    STATE.replace(Trace {
        limit: 65536,
        ..Trace::default()
    });
    OBSERVE.set(true);
    assert_eq!(branch(&args), 0);
    OBSERVE.set(false);
    println!();
    let t = STATE.take();
    assert_eq!(t.tokens.join(&0), lexical);
    assert_eq!(t.tickets, [0]);
    assert_eq!(t.private, expected);
    assert_eq!(t.chunks.concat(), expected);
    assert!(check_output(&members, std::str::from_utf8(expected).unwrap()).is_ok());
    // The two symbol slots and the single call slot must come by slice
    // from the corresponding arguments, independent of their hex content.
    let mut symbols = Vec::new();
    for m in &members {
        symbols.push(m.implementation.as_bytes());
        if m.authority.len() > 1 {
            symbols.push(&m.authority[1..65]);
        }
    }
    assert_eq!(
        t.chunks
            .iter()
            .filter(|c| c.len() == 64)
            .map(Vec::as_slice)
            .collect::<Vec<_>>(),
        symbols
    );
    let has_sub = expected
        .windows(b"checked_sub".len())
        .any(|w| w == b"checked_sub");
    for (i, mutation) in MUTANTS.into_iter().enumerate() {
        STATE.replace(Trace {
            limit: 65536,
            ..Trace::default()
        });
        let status = mutation(&args);
        let bytes = STATE.take().private;
        if i < 4 {
            assert_eq!(status, 0);
            let unaffected = i < 2 && !has_sub;
            assert_eq!(bytes == expected, unaffected);
            assert_eq!(
                check_output(&members, std::str::from_utf8(&bytes).unwrap()).is_ok(),
                unaffected
            );
        } else {
            assert_eq!(status, 1);
            assert!(bytes.is_empty());
        }
    }
    // Directly check the extracted branch's final-frame rejection even
    // though a malformed frame cannot enter via the real adapter.
    for pos in [2, 3, 6, 7] {
        let original = args[pos].clone();
        for cut in 0..original.len() {
            args[pos] = original[..cut].to_vec();
            STATE.replace(Trace {
                limit: 65536,
                ..Trace::default()
            });
            assert_eq!(branch(&args), 1);
            assert!(STATE.take().private.is_empty());
        }
        args[pos] = original;
    }
    assert_eq!(members[caller].authority.len(), 243);
}

thread_local!(static OBSERVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

fn vocabulary() {
    // Independent negative boundary for the Rust guards. Exercise every
    // possible single-byte hex position, including non-ASCII and separators.
    for i in 0..64 {
        let mut pin = [b'0'; 64];
        for b in 0..=255u8 {
            pin[i] = b;
            assert_eq!(
                std::str::from_utf8(&pin).is_ok_and(unit::pin),
                b"0123456789abcdef".contains(&b)
            );
        }
    }
    let atoms = [
        "left",
        "right",
        "(right - left)",
        "(left - right)",
        "left - right",
        "(left + right)",
        "Left",
        "0",
        "left ",
        "",
    ];
    for (i, a) in atoms.iter().enumerate() {
        for (j, b) in atoms.iter().enumerate() {
            let body = format!("{{ if (left < right) {{ return {a}; }} return {b}; }}");
            assert_eq!(
                unit::operands(&body),
                (i <= 2 && matches!(j, 0 | 1 | 3)).then_some((*a, *b))
            );
        }
    }
    for t in ["U8", "U64", "I32", "USize", "Bool", "I64"] {
        for u in ["U8", "U64", "I32", "USize", "Bool", "I64"] {
            let sig = format!("(left: {t}, right: {u}) -> {t}");
            assert_eq!(
                unit::abi(&sig).is_some(),
                t == u && matches!(t, "U8" | "U64" | "I32")
            );
        }
    }
}
