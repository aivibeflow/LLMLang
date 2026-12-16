//! Name-preserving shapes of the two shipped byte-only command dispatchers.
pub(super) const FULL: &str = r#"{
    let __source_mode = if __implementation == b"b1deebc6be8ed05309aa9b255bc7189d03c77e638605d46f1c622f37aa29db37" { 4_u8 } else { 3_u8 };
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




    let __supported = match __implementation {
        b"b1deebc6be8ed05309aa9b255bc7189d03c77e638605d46f1c622f37aa29db37" => __source_signature == b"(args: LaunchArgs) -> ExitStatus"
            && __signature == b"db81768e3d6e813f315bc28fb67fa8909a31cbbfdd7f181ddf5d7b968f63159d"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc" => __source_signature == b"(input: ByteSlice, start: Usize) -> Usize"
            && __signature == b"6121931ff48bc84a61d2112fc1c9f15a84833e5cdd1c0beba44aa5454b336585"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338" => __source_signature == b"(input: ByteSlice) -> ByteVec"
            && __signature == b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f" => __source_signature == b"(input: ByteSlice, start: Usize, token: ByteSlice) -> Usize"
            && __signature == b"383c79c6720b77120dee63c21b27b1b4ca0d89fbc854a8e39d25dcf6d595e999"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465" => __source_signature == b"(input: ByteSlice, start: Usize, expected: ByteSlice) -> Usize"
            && __signature == b"b65bd87576b56e8e4c4add79ebf2339745874bb2c56504f8ec43ff544f94125f"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1" => __source_signature == b"(input: ByteSlice, start: Usize, result: \"&mut [U8]\") -> Usize"
            && __signature == b"19406f536b6f06a18f44813d1057eb5407c5050f5a2941e396441bf35d368845"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4" => __source_signature == b"(input: ByteSlice, start: Usize) -> U8"
            && __signature == b"e9737d97e5711b93bb9bbdf1017442bd469197847a89ac41e57ed0efc8fbe3e6"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9" => __source_signature == b"(input: ByteSlice) -> U8"
            && __signature == b"d4759e6aaf91a12e1a979067ac3fd110e9fb09f83456b08a746e022d2e63a209"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db" => __source_signature == b"(input: ByteSlice, links: ByteSlice) -> ByteVec"
            && __signature == b"aa692fb90f330a226df6c99df76f001d692f21f6b4b58f7cfbd1a3faee5b41f5"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06" => __source_signature == b"(input: ByteSlice, links: ByteSlice) -> ByteVec"
            && __signature == b"aa692fb90f330a226df6c99df76f001d692f21f6b4b58f7cfbd1a3faee5b41f5"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9" => __source_signature == b"(input: ByteSlice, result: \"&mut [U8]\") -> Bool"
            && __signature == b"0d53421d29b0c1803633892ce957c782170b5d04eab88082aaebb70246fb8101"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de" => __source_signature == b"(input: ByteSlice) -> ByteVec"
            && __signature == b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6" => __source_signature == b"(input: ByteSlice) -> ByteVec"
            && __signature == b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0" => __source_signature == b"(frame: ByteSlice, implementation: ByteSlice, contract: ByteSlice) -> ByteVec"
            && __signature == b"3dca43e6820db208e19bf26aa4c41d82a2e4b43db496ddd1b48145886cb73b84"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868" => __source_signature == b"(source: ByteSlice, implementation: ByteSlice, contract: ByteSlice) -> ByteVec"
            && __signature == b"e871babd0cd392c1fb91ab2579242d84feceab67567af3152cf2745ea3e366a6"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26" => __source_signature == b"(input: ByteSlice) -> ByteVec"
            && __signature == b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0" => __source_signature == b"(input: ByteSlice) -> ByteVec"
            && __signature == b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690" => __source_signature == b"(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, result: \"&mut [U8]\") -> Bool"
            && __signature == b"a4bb24bbfe4f2e76d73db2ddb130004a7cd912f15879f92221fa48160b2aa880"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5" => __source_signature == b"(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, source_mode: U8, links: ByteSlice) -> ByteVec"
            && __signature == b"0b278535301d983e02c18b5d1786248d2246c59c4988b98329a8dbe9ee35d546"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        b"f44536836c8f7fc68d4860771312e6db07f6774a4ddd5e5a5dcd391b0caefaae" => __source_signature == b"(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec"
            && __signature == b"c6e8084a63736d84ef835807d674ef4efa90233aeec767b0a4e60f203b16f88a"
            && __contract == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        _ => false,
    };
    if !__supported || __links != b"d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c" {
        return stdlib::to_vec(b"");
    }
    call("__command_leaf_provider", "__scan_contract", __body)
}"#;

pub(super) const COMBINED: &str = r#"{
    if __full && (__implementation == b"b1deebc6be8ed05309aa9b255bc7189d03c77e638605d46f1c622f37aa29db37" || __implementation == b"d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc" || __implementation == b"abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338" || __implementation == b"8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4" || __implementation == b"a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9" || __implementation == b"d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26" || __implementation == b"64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0" || __implementation == b"407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690" || __implementation == b"3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5" || __implementation == b"f44536836c8f7fc68d4860771312e6db07f6774a4ddd5e5a5dcd391b0caefaae") || __implementation == b"5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f" || __implementation == b"80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465" || __implementation == b"cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1" || __implementation == b"460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db" || __implementation == b"b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06" || __implementation == b"dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9" || __implementation == b"e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de" || __implementation == b"085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6" || __implementation == b"71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0" || __implementation == b"747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868" {
        return call("__command_dispatch_provider", "__scan_contract", __input, __implementation, __contract, __signature, __links);
    }
    let __source_mode = 3_u8;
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



    call("__command_multi_provider", "__scan_contract", __body, __source_signature, __implementation, __signature, __links, __full)
}"#;
