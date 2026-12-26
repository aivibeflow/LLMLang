//! Named bodies of the shipped framing UTF-8 scan and JSON renderer.
pub(super) const SCAN: &str = r#"{
    let __limit = slice::len(__input);
    let mut __cursor: USize = 0;
    while __cursor < __limit {
        let __lead = __input[__cursor];
        __cursor += 1;
        if __lead <= 127 {
            continue;
        }
        let __extra: USize = if __lead >= 194 && __lead <= 223 {
            1
        } else if __lead >= 224 && __lead <= 239 {
            2
        } else if __lead >= 240 && __lead <= 244 {
            3
        } else {
            return false;
        };
        if __extra > __limit - __cursor {
            return false;
        }
        let __first = __input[__cursor];
        if (__lead == 224 && __first < 160) || (__lead == 237 && __first > 159)
            || (__lead == 240 && __first < 144) || (__lead == 244 && __first > 143) {
            return false;
        }
        let __end = __cursor + __extra;
        while __cursor < __end {
            let __byte = __input[__cursor];
            if __byte < 128 || __byte > 191 {
                return false;
            }
            __cursor += 1;
        }
    }
    true
}"#;

pub(super) const RENDER: &str = r#"{
    let mut __output = stdlib::to_vec(__prefix);
    if !call("__utf8_scan", "__scan_contract", __input) { return stdlib::to_vec(&b""[..]); }
    stdlib::push_value(__output, b'"');
    let __hex = b"0123456789abcdef";
    let mut __start: USize = 0;
    while __start < slice::len(__input) {
        let __byte = __input[__start];
        match __byte {
            8 => stdlib::extend_from_slice(__output, b"\\b"),
            9 => stdlib::extend_from_slice(__output, b"\\t"),
            10 => stdlib::extend_from_slice(__output, b"\\n"),
            12 => stdlib::extend_from_slice(__output, b"\\f"),
            13 => stdlib::extend_from_slice(__output, b"\\r"),
            b'"' => stdlib::extend_from_slice(__output, b"\\\""),
            b'\\' => stdlib::extend_from_slice(__output, b"\\\\"),
            0..=31 => {
                let __escape = [b'\\', b'u', b'0', b'0', __hex[(__byte >> 4) as USize], __hex[(__byte & 15) as USize]];
                stdlib::extend_from_slice(__output, &__escape[..]);
            }
            _ => stdlib::push_value(__output, __byte),
        }
        __start += 1;
    }
    stdlib::push_value(__output, b'"');
    __output
}"#;
