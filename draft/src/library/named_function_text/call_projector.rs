//! Exact source form for the bootstrap scalar call projector.

pub(super) const CALLS: [&str; 3] = ["__root_field_reader", "__call_helper", "__call_operands"];

pub(super) const SOURCE: &str = r#"{
    let __length = slice::len(__input);
    let mut __starts = [0 as USize; 14];
    let mut __ends = [0 as USize; 14];
    let mut __offset: USize = 0;
    let mut __field: USize = 0;
    while __field < 14 {
        let __end = call("__root_field_reader", "__scan_contract", __input, __offset);
        if __end > __length {
            return stdlib::to_vec(b"");
        }
        __offset += 4;
        let __count = __end - __offset;
        if __field == 0 || __field == 2 || __field == 3 || __field == 6 || __field == 8 || __field == 9 || __field == 12 {
            if __count != 64 {
                return stdlib::to_vec(b"");
            }
            let mut __byte: USize = 0;
            while __byte < __count {
                match __input[__offset + __byte] {
                    b'0'..=b'9' | b'a'..=b'f' => (),
                    _ => return stdlib::to_vec(b""),
                }
                __byte += 1;
            }
        }
        __starts[__field] = __offset;
        __offset += __count;
        __ends[__field] = __offset;
        __field += 1;
    }
    if __offset != __length || __starts[4] != __ends[4] || __starts[5] != __ends[5]
        || __starts[10] != __ends[10] || __starts[11] != __ends[11] {
        return stdlib::to_vec(b"");
    }
    let __signature = &__input[__starts[12]..__ends[12]];
    if &__input[__starts[13]..__ends[13]] != b"(left: I32, right: I32) -> I32"
        || &__input[__starts[3]..__ends[3]] != __signature || &__input[__starts[9]..__ends[9]] != __signature
        || &__input[__starts[0]..__ends[0]] == &__input[__starts[6]..__ends[6]] {
        return stdlib::to_vec(b"");
    }
    let __first = call("__call_helper", "__scan_contract", &__input[__starts[1]..__ends[1]]);
    let __second = call("__call_helper", "__scan_contract", &__input[__starts[7]..__ends[7]]);
    let (__helper, __caller, __helper_op): (USize, USize, U8) = match (__first, __second) {
        (0, 0) => return stdlib::to_vec(b""),
        (0, __op) => (6, 0, __op),
        (__op, 0) => (0, 6, __op),
        _ => return stdlib::to_vec(b""),
    };
    let mut __operands = [0_u8; 3];
    if !call("__call_operands", "__scan_contract",
        &__input[__starts[__caller + 1]..__ends[__caller + 1]],
        &__input[__starts[__helper]..__ends[__helper]],
        &__input[__starts[__helper + 2]..__ends[__helper + 2]],
        &mut __operands[..]) {
        return stdlib::to_vec(b"");
    }

    // The helper has a four-byte header and three five-byte records.
    let mut __frame = stdlib::to_vec(b"LSC\x00\x13LSW\x02");
    let __parameters = b"p\x00\x00\x00\x00p\x01\x00\x00\x00";
    stdlib::extend_from_slice(__frame, __parameters);
    stdlib::extend_from_slice(__frame, &[__helper_op, 0, 1, 0, 0]);
    stdlib::extend_from_slice(__frame, b"LSW\x02");
    stdlib::extend_from_slice(__frame, __parameters);
    stdlib::extend_from_slice(__frame, &[b'C', 0, __operands[0], __operands[1], 0]);
    stdlib::extend_from_slice(__frame, b"c\x00\x00\x00\x01");
    stdlib::extend_from_slice(__frame, &[__operands[2], 2, 3, 0, 0]);
    __frame
}"#;
