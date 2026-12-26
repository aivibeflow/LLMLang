// Independent record builders for observations on sealed emitted members.
fn fields(parts: &[&[u8]]) -> Vec<u8> {
    let mut out = vec![];
    for p in parts {
        out.extend((p.len() as u32).to_le_bytes());
        out.extend_from_slice(p);
    }
    out
}
fn constant(out: &mut Vec<u8>, n: i32) {
    out.push(b'c');
    out.extend(n.to_be_bytes());
}
fn args(tag: &[u8]) -> Vec<u8> {
    let mut out = tag.to_vec();
    out.push(2);
    for i in 0..2 {
        out.extend([b'p', i, 0, 0, 0]);
    }
    out
}
fn main() {
    let mut cases = 0;
    macro_rules! check {
        ($actual:expr,$expected:expr) => {{
            assert_eq!($actual, Ok($expected));
            cases += 1;
        }};
    }
    let imp = [b'a'; 64];
    let req = [b'b'; 64];
    let sig = [b'c'; 64];
    let other = [b'd'; 64];
    for v in [0, 1, 127, 128, 255, 256, 65535, 65536, 0x12345678, i32::MAX] {
        for sign in [-1, 1] {
            let fallback = v * sign;
            let read=format!("{{if offset < 0_i32 {{return {fallback}_i32;}} let index = offset as USize; if index >= slice::len(input) {{return {fallback}_i32;}} return input[index] as I32;}}");
            let mut expected = args(b"LSR");
            constant(&mut expected, fallback);
            expected.extend([b'G', 0, 1, 2, 0]);
            check!(owned_emit_read(read.as_bytes()), expected);
            check!(owned_emit_read(format!("{read}!").as_bytes()), vec![]);
            if fallback != 3 {
                check!(
                    owned_emit_read(
                        read.replacen(&format!("return {fallback}_i32"), "return 3_i32", 1)
                            .as_bytes()
                    ),
                    vec![]
                );
            }
        }
        let src=format!("{{if index < 0_i32 {{return -1_i32;}} if {v}_i32 < index {{return -1_i32;}} return 13_i32 + index * 257_i32;}}");
        let mut offset = b"LSX\x01p\0\0\0\0".to_vec();
        constant(&mut offset, 0);
        offset.extend([b'<', 0, 1, 0, 0, b'b', 2, 6, 0, 0]);
        constant(&mut offset, -1);
        offset.extend([b'r', 4, 0, 0, 0]);
        constant(&mut offset, v);
        offset.extend([b'<', 6, 0, 0, 0, b'b', 7, 11, 0, 0]);
        constant(&mut offset, -1);
        offset.extend([b'r', 9, 0, 0, 0]);
        constant(&mut offset, 13);
        constant(&mut offset, 257);
        offset.extend([b'*', 0, 12, 0, 0, b'+', 11, 13, 0, 0]);
        check!(owned_emit_offset(src.as_bytes()), offset);
        check!(owned_emit_offset(src[..src.len() - 1].as_bytes()), vec![]);
    }
    for mask in 0..16 {
        let a = mask & 1;
        let b = (mask >> 1) & 1;
        let c = (mask >> 2) & 1;
        let d = (mask >> 3) & 1;
        let names = ["length", "capacity"];
        let src = format!(
            "{{if {} < {} {{return {c}_i32;}} return {d}_i32;}}",
            names[a], names[b]
        );
        let wire = fields(&[
            &imp,
            src.as_bytes(),
            &req,
            &sig,
            b"",
            b"",
            &sig,
            b"(length: I32, capacity: I32) -> I32",
        ]);
        let mut out = args(b"LSX");
        out.extend([b'<', a as u8, b as u8, 0, 0, b'b', 2, 6, 0, 0]);
        constant(&mut out, c as i32);
        out.extend([b'r', 4, 0, 0, 0]);
        constant(&mut out, d as i32);
        let project = |input: &[u8]| owned_row_projector(input, &imp, &req, &sig, 0, b"");
        check!(project(&wire), out);
        for end in 0..wire.len() {
            check!(project(&wire[..end]), vec![]);
        }
        check!(
            owned_row_projector(&wire, &other, &req, &sig, 0, b""),
            vec![]
        );
        check!(
            owned_row_projector(&wire, &imp, &other, &sig, 0, b""),
            vec![]
        );
        check!(
            owned_row_projector(&wire, &imp, &req, &other, 0, b""),
            vec![]
        );
        check!(project(&[wire.as_slice(), b"X"].concat()), vec![]);
    }
    for op in ['+', '-', '*'] {
        for a in 0..2 {
            for b in 0..2 {
                let names = ["left", "right"];
                let helper = format!("{{return left {op} right;}}");
                let caller = format!(
                    "{{let delta=call(\"{}\",\"{}\",{},{});return delta-1_i32;}}",
                    "a".repeat(64),
                    "b".repeat(64),
                    names[a],
                    names[b]
                );
                let h = fields(&[&imp, helper.as_bytes(), &req, &sig, b"", b""]);
                let r = fields(&[&other, caller.as_bytes(), &req, &sig, b"", b""]);
                let signature = fields(&[&sig, b"(left: I32, right: I32) -> I32"]);
                let mut function = args(b"LSW");
                function.extend([op as u8, 0, 1, 0, 0]);
                let mut expected = b"LSC".to_vec();
                expected.extend((function.len() as u16).to_be_bytes());
                expected.extend(function);
                expected.extend(args(b"LSW"));
                expected.extend([b'C', 0, a as u8, b as u8, 0]);
                constant(&mut expected, 1);
                expected.extend([b'-', 2, 3, 0, 0]);
                for (first, second) in [(&h, &r), (&r, &h)] {
                    let mut wire =
                        [first.as_slice(), second.as_slice(), signature.as_slice()].concat();
                    check!(owned_project_call(&wire), expected.clone());
                    wire[4] = b'G';
                    check!(owned_project_call(&wire), vec![]);
                }
            }
        }
    }
    for end in 0..=14 {
        let src = &b"pub fn scalar!"[..end];
        check!(
            owned_rewrite_prefix(src, b"A", b"B"),
            if end == 14 {
                b"fn pinned_A_B!".to_vec()
            } else {
                vec![]
            }
        );
    }
    let pins = [
        "1".repeat(64),
        "2".repeat(64),
        "3".repeat(64),
        "4".repeat(64),
    ];
    let links = pins.concat();
    let [a, b, c, d] = &pins;
    let source = format!(
        r#"{{
        if count < 1_i32 || count > 256_i32 {{ return 0_i32; }}
        let mut index = 0_i32; let mut end = 4_i32;
        while index < count {{
            let offset = match call("{a}", "{b}", index) {{
                Ok(value) => value, Err(_) => return 0_i32,
            }};
            if offset < 0_i32 || offset > 1279_i32 {{return 0_i32;}}
            let last = offset + 4_i32;
            if call("{c}", "{d}", input, last) < 0_i32 {{return 0_i32;}}
            end = last + 1_i32; index += 1_i32;
        }}
        if call("{c}", "{d}", input, end) >= 0_i32 {{return 0_i32;}}
        return 1_i32;
    }}"#
    );
    let joined =
        String::from_utf8(owned_emit_join(source.as_bytes(), links.as_bytes()).unwrap()).unwrap();
    let observed: Vec<_> = joined
        .split("pinned_")
        .skip(1)
        .map(|x| x.split_once('(').unwrap().0.to_owned())
        .collect();
    assert_eq!(
        observed,
        [format!("{a}_{b}"), format!("{c}_{d}"), format!("{c}_{d}")]
    );
    cases += 1;
    for i in 0..links.len() {
        let mut changed = links.as_bytes().to_vec();
        changed[i] = b'e';
        check!(owned_emit_join(source.as_bytes(), &changed), vec![]);
    }
    let truncated = fields(&[&imp, b"{}", &req, &sig, b"", b"", &sig]);
    check!(
        owned_guard_dispatch(&truncated, &imp, &req, &sig, b""),
        vec![]
    );
    check!(
        owned_command_full(&truncated, &imp, &req, &sig, b""),
        vec![]
    );
    for full in [false, true] {
        check!(
            owned_command_dispatch(&truncated, &imp, &req, &sig, b"", full),
            vec![]
        );
        check!(
            owned_command_multi(b"{}", b"", &imp, &sig, b"", full),
            vec![]
        );
    }
    check!(owned_guard_rewrite(b"{}", b"", &imp, &sig, b""), vec![]);
    check!(owned_command_leaf(b"{}"), vec![]);
    check!(owned_rewrite_launcher(b"{}"), vec![]);
    check!(owned_rewrite_renderer(b"{}"), vec![]);
    check!(owned_emit_validator(b"{}", links.as_bytes()), vec![]);
    let sig = b"(input: ByteSlice) -> ByteVec";
    for (src, expected) in [
        ("U8", "u8"),
        ("xUsize", "xusize"),
        ("slice::len(", "<[_]>::len("),
        ("\"U8\"U8", "\"U8\"u8"),
        ("'U8'", "'U8'"),
        ("U", "U"),
    ] {
        check!(
            owned_authenticated_source(src.as_bytes(), sig),
            format!("fn lower_command_entry(input: &[u8]) -> Vec<u8> {expected}").into_bytes()
        );
    }
    check!(owned_authenticated_source(b"\"U8", sig), vec![]);
    check!(owned_authenticated_source(b"U8", b""), vec![]);
    let archived = include_bytes!("validator-input");
    // Separate test vector only. The historical Usize spelling fails the
    // selected recognizer; the current token spelling is USize.
    let current = std::str::from_utf8(archived)
        .unwrap()
        .replace("Usize", "USize");
    let validator = current.as_bytes();
    let links = include_bytes!("validator-links");
    check!(owned_emit_validator(archived, links), vec![]);
    let rendered = String::from_utf8(owned_emit_validator(validator, links).unwrap()).unwrap();
    let symbols: Vec<_> = rendered
        .split("pinned_")
        .skip(1)
        .map(|p| p.split_once('(').unwrap().0.to_owned())
        .collect();
    let names: Vec<_> = links
        .chunks_exact(128)
        .map(|p| {
            format!(
                "{}_{}",
                std::str::from_utf8(&p[..64]).unwrap(),
                std::str::from_utf8(&p[64..]).unwrap()
            )
        })
        .collect();
    assert_eq!(symbols, names);
    cases += 1;
    for i in 0..links.len() {
        let mut changed = *links;
        changed[i] = if changed[i] == b'1' { b'2' } else { b'1' };
        check!(owned_emit_validator(validator, &changed), vec![]);
    }
    let mut archive = &include_bytes!("command-inputs")[..];
    let links = include_bytes!("command-links");
    // Row indices refer only to the digest-checked archive order. Two
    // additional keys of the full handler do not occur in this archive.
    let both = [11, 16, 28, 6, 23, 31, 32, 0, 14, 15];
    let full_only = [30, 22, 18, 21, 29, 12, 5, 3];
    let mut ordinal = 0;
    while !archive.is_empty() {
        let row = archive;
        let mut data = [&b""[..]; 8];
        for field in &mut data {
            let n = u32::from_le_bytes(archive[..4].try_into().unwrap()) as usize;
            (*field, archive) = archive[4..].split_at(n);
        }
        let payload = &row[..row.len() - archive.len()];
        let [pin, body, contract, signature, ..] = data;
        let got = owned_command_full(payload, pin, contract, signature, links).unwrap();
        assert_eq!(
            !got.is_empty(),
            both.contains(&ordinal) || full_only.contains(&ordinal)
        );
        cases += 1;
        if both.contains(&ordinal) {
            check!(
                owned_command_dispatch(payload, pin, contract, signature, links, false),
                got.clone()
            );
        } else {
            // Compare fallback to the selected multi-handler on identical
            // decoded fields. Full-only cases never bypass that handler.
            let alternate =
                owned_command_multi(body, data[7], pin, signature, links, false).unwrap();
            check!(
                owned_command_dispatch(payload, pin, contract, signature, links, false),
                alternate
            );
        }
        ordinal += 1;
        if !got.is_empty() {
            check!(
                owned_command_dispatch(payload, pin, contract, signature, links, true),
                got.clone()
            );
            check!(owned_command_leaf(body), got);
            check!(
                owned_command_full(payload, pin, contract, signature, &links[1..]),
                vec![]
            );
            check!(
                owned_command_dispatch(payload, pin, contract, &other, links, true),
                vec![]
            );
        }
    }
    assert_eq!(ordinal, 33);
    println!("{cases} emission comparisons");
}
