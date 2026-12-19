//! Name-preserving template of the compiler's eight-field projector.

pub(super) const CALLS: [&str; 8] = ["__root_field_reader", "__root_launcher_rewrite", "__root_renderer_rewrite", "__root_validator", "__root_join", "__root_offset", "__root_read", "__root_operand_guard"];

pub(super) const SOURCE: &str = r#"{
    let __length = slice::len(__input);
    let mut __starts = [0 as USize; 8];
    let mut __ends = [0 as USize; 8];
    let mut __offset: USize = 0;
    let mut __field: USize = 0;
    while __field < 8 {
        let __end = call("__root_field_reader", "__scan_contract", __input, __offset);
        if __end > __length {
            return stdlib::to_vec(b"");
        }
        __offset += 4;
        if __field == 0 || __field == 2 || __field == 3 || __field == 6 {
            if __end - __offset != 64 {
                return stdlib::to_vec(b"");
            }
            let mut __byte = __offset;
            while __byte < __end {
                match __input[__byte] {
                    b'0'..=b'9' | b'a'..=b'f' => (),
                    _ => return stdlib::to_vec(b""),
                }
                __byte += 1;
            }
        }
        __starts[__field] = __offset;
        __ends[__field] = __end;
        __offset = __end;
        __field += 1;
    }

    let __platform_ok = if __source_mode == 4 {
        &__input[__starts[4]..__ends[4]] == b"x86_64" && &__input[__starts[5]..__ends[5]] == b"linux"
    } else {
        __starts[4] == __ends[4] && __starts[5] == __ends[5]
    };
    if __offset != __length || !__platform_ok

        || &__input[__starts[0]..__ends[0]] != __implementation
        || &__input[__starts[2]..__ends[2]] != __contract
        || &__input[__starts[3]..__ends[3]] != __signature
        || &__input[__starts[6]..__ends[6]] != __signature {
        return stdlib::to_vec(b"");
    }
    let __source_signature = &__input[__starts[7]..__ends[7]];
    let __body = &__input[__starts[1]..__ends[1]];



    if __source_mode == 4 {
        if __source_signature != b"() -> U8" || __implementation != b"55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45"
            || __contract != b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" || __links != b"8467d0fcc441b3e7a60b61736a57c534afb80b3106d6abaeaa74947af2cd668f" {
            return stdlib::to_vec(b"");
        }
        return call("__root_launcher_rewrite", "__scan_contract", __body);
    }
    if __source_mode == 3 {
        if __source_signature != b"(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec"
            || __implementation != b"bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3"
            || __contract != b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
            || __signature != b"92cc8408632a0ca1e8854bdc7a9a0fc230e49f614542ad8cd54c40e4dab9bef8"
            || __links != b"d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c" {
            return stdlib::to_vec(b"");
        }
        return call("__root_renderer_rewrite", "__scan_contract", __body);
    }
    if __source_mode == 2 {
        if __source_signature != b"(input: ByteSlice, callee_arity: U8) -> Bool" {
            return stdlib::to_vec(b"");
        }
        return call("__root_validator", "__scan_contract", __body, __links);
    }
    if __source_mode == 1 {

        if __source_signature != b"(input: ByteSlice, count: I32) -> I32" || slice::len(__links) != 256
            || __implementation == &__links[..64] || __implementation == &__links[128..192] {
            return stdlib::to_vec(b"");
        }
        return call("__root_join", "__scan_contract", __body, __links);
    }
    if __source_signature == b"(index: I32) -> I32" {
        return call("__root_offset", "__scan_contract", __body);
    }
    if __source_signature == b"(input: ByteSlice, offset: I32) -> I32" {
        return call("__root_read", "__scan_contract", __body);
    }
    if __source_signature != b"(length: I32, capacity: I32) -> I32" {
        return stdlib::to_vec(b"");
    }
    let mut __operands = [0_u8; 4];
    if !call("__root_operand_guard", "__scan_contract", __body, &mut __operands[..]) {
        return stdlib::to_vec(b"");
    }
    let mut __frame = stdlib::to_vec(b"LSX\x02p\x00\x00\x00\x00p\x01\x00\x00\x00");
    stdlib::extend_from_slice(__frame, &[b'<', __operands[0], __operands[1], 0, 0]);
    stdlib::extend_from_slice(__frame, b"b\x02\x06\x00\x00");
    stdlib::extend_from_slice(__frame, &[b'c', 0, 0, 0, __operands[2]]);
    stdlib::extend_from_slice(__frame, b"r\x04\x00\x00\x00");
    stdlib::extend_from_slice(__frame, &[b'c', 0, 0, 0, __operands[3]]);
    __frame
}"#;
