"""Compare active exports to immutable stage0 output and independent boundary values."""

from framing_dispatch_sources import PINS, RENDERERS
from unified_framing_vector_e2e import FRAMING, historical_sources, run_native_witness
from unified_record_program_e2e import field


def archive(stage0, work):
    signatures = dict.fromkeys(RENDERERS, ("a:&[u8],b:&[u8]", "Vec<u8>"))
    signatures.update({
        "46bd": ("a:&[u8],b:&mut [u8]", "usize"),
        "9e61": ("a:&mut [u8],b:&[u8],c:u64", "bool"),
        "c1b4": ("a:&[u8],b:&mut [u8]", "bool"),
        "8656": ("a:&[u8],b:&[u8],c:&mut [u8]", "bool"),
        "c0c6": ("a:&[u8],b:u8,c:&mut [u8]", "bool"),
        "df1b": ("a:&[u8],b:u8,c:&[u8],d:bool", "Vec<u8>"),
    })
    wrappers = ""
    for key, (args, result) in signatures.items():
        operands = ",".join(a.split(":")[0] for a in args.split(","))
        wrappers += f"pub fn f{key}({args})->{result}{{llmlang_source_{PINS[key]}({operands})}}\n"
    return historical_sources(stage0, work, wrappers=wrappers)[0]


def examples():
    text = field(10, b"X")
    error = field(10, b"Y") + field(18, text)
    declaration = field(10, text) + field(18, text) + field(26, error) + field(34, text)
    groups = field(10, field(10, b"foo") + b"\x10\x01") + field(18, declaration)
    outcome = field(10, b"K") + field(74, b"\x02\x81\x01")
    syscall = text + field(26, b"A") + field(34, b"B") + field(42, outcome) + field(66, declaration)
    entry = field(10, syscall)
    boundary = text + field(18, b"Y") + field(50, text + field(18, b"B")) + field(58, entry)
    return dict(zip(RENDERERS, [text, text, error, declaration, groups, outcome, syscall, entry,
                                boundary, field(50, boundary)], strict=True))


def witness(work, built, historical):
    checks = ['fn main() {']
    for key, data in examples().items():
        checks.append(f"""
        let good: &[u8] = &{list(data)};
        let oversized = vec![0u8; 32769];
        for input in [good, &good[..good.len()-1], b"", b"\\xff", &oversized] {{
            let expected = llmlang_historical::f{key}(input, b"prefix");
            assert_eq!(!expected.is_empty(), input == good, "{key}");
            if input == good {{ assert!(expected.starts_with(b"prefix")); }}
            assert_eq!(active_{key}(input, b"prefix").unwrap(), expected, "{key}");
        }}""")
    checks.append(r'''
    let mut entries = [0u8; 41];
    let mut reference = entries;
    let id = "a".repeat(64);
    let index = format!("{{\"{id}\":8}}\n");
    for (input, expected) in [("{}", 0), ("{}\n", 1), (&index, 2)] {
        assert_eq!(llmlang_historical::f46bd(input.as_bytes(), &mut reference), expected);
        assert_eq!(active_46bd(input.as_bytes(), &mut entries).unwrap() as usize, expected);
        assert_eq!(entries, reference);
    }
    for (offset, expected) in [(9, false), (8, true), (8, false)] {
        assert_eq!(llmlang_historical::f9e61(&mut reference, &[0xaa;32], offset), expected);
        assert_eq!(active_9e61(&mut entries, &[0xaa;32], offset).unwrap(), expected);
        assert_eq!(entries, reference);
    }
    assert_eq!(active_46bd(index.as_bytes(), &mut entries[..40]).unwrap(), 0);
    for (block, size, valid) in [(b"\x50hello".as_slice(), 5, true),
            (b"\x13a\x01\x00\x50hello", 13, true), (b"\x13a\0\0\x50hello", 13, false),
            (b"\x50hello", 4, false), (b"\xf0", 8, false)] {
        let mut out = vec![0;size];
        let mut want = out.clone();
        assert_eq!(llmlang_historical::fc1b4(block, &mut want), valid);
        assert_eq!(active_c1b4(block, &mut out).unwrap(), valid);
        assert_eq!(out, want);
    }
    let package = format!("{{\"name\":\"test\",\"selection\":{{\"version\":\"1\",\"entry_point\":null}},\"snapshot_id\":\"{id}\"}}\n");
    let mut labels = [0;322];
    let mut want = labels;
    assert!(llmlang_historical::f8656(package.as_bytes(), id.as_bytes(), &mut want));
    assert!(active_8656(package.as_bytes(), id.as_bytes(), &mut labels).unwrap());
    assert_eq!(labels, want);
    assert!(!active_8656(package.as_bytes(), id.as_bytes(), &mut labels[..321]).unwrap());
    let mut fields = [0;48];
    let mut want = fields;
    let mut record = format!("\x12\x40{id}\x1a\x08function").into_bytes();
    assert!(llmlang_historical::fc0c6(&record, 6, &mut want));
    assert!(active_c0c6(&record, 6, &mut fields).unwrap());
    assert_eq!(fields, want);
    let json = llmlang_historical::fdf1b(&record, 6, &want, false);
    assert!(!json.is_empty());
    assert_eq!(active_df1b(&record, 6, &fields, false).unwrap(), json);
    *record.last_mut().unwrap() = 255;
    assert!(!active_c0c6(&record, 6, &mut fields).unwrap());
    let prefix = format!("\x12\x40{id}\x1a\x40{id}\x22\x08VERIFIED\x2a\x40{id}");
    for (stamp, valid) in [("0", true), ("00", false), ("x", false),
            ("340282366920938463463374607431768211455", true),
            ("340282366920938463463374607431768211456", false)] {
        let mut run = prefix.as_bytes().to_vec();
        run.extend_from_slice(&[58, stamp.len() as u8]);
        run.extend_from_slice(stamp.as_bytes());
        assert_eq!(llmlang_historical::fc0c6(&run, 15, &mut want), valid);
        assert_eq!(active_c0c6(&run, 15, &mut fields).unwrap(), valid);
        if valid { assert_eq!(&fields[..40], &want[..40]); }
    }
}''')
    program = "\n".join(checks)
    for key in (*RENDERERS, "46bd", "9e61", "c1b4", "8656", "c0c6", "df1b"):
        symbol = built["exports"][FRAMING + ".helper_" + key]
        program = program.replace("active_" + key, "llmlang_native::" + symbol)
    run_native_witness(work, built, 0, "dispatch", program, historical=historical)
