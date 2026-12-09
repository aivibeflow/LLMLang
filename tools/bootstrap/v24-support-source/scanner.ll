
{
    let header = if links == b"scanner (input: ByteSlice, links: ByteSlice) -> ByteVec" {
        &b"fn lower_authenticated_source(input: &[u8], links: &[u8]) -> Vec<u8> "[..]
    } else if links == b"full-lexer (input: ByteSlice, links: ByteSlice) -> ByteVec" {
        &b"fn v24_lower_full(input: &[u8], links: &[u8]) -> Vec<u8> "[..]
    } else if links == b"package-launcher (args: LaunchArgs) -> ExitStatus" {
        &b"fn llmlang_package_entry(args: LaunchArgs) -> ExitStatus "[..]
    } else if links == b"085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6 (input: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6 (input : & [u8]) -> Vec < u8 > "[..]
    } else if links == b"3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5 (input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, source_mode: U8, links: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5 (input : & [u8] , implementation : & [u8] , contract : & [u8] , signature : & [u8] , source_mode : u8 , links : & [u8]) -> Vec < u8 > "[..]
    } else if links == b"40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139 (index: I32) -> I32" {
        &b"fn llmlang_source_40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139 (index : I32) -> core :: result :: Result < I32 , LlmlangError > { Ok((|| -> i32 "[..]
    } else if links == b"407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690 (input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, result: \"&mut [U8]\") -> Bool" {
        &b"fn llmlang_source_407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690 (input : & [u8] , implementation : & [u8] , contract : & [u8] , result : & mut [u8]) -> bool "[..]
    } else if links == b"460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db (input: ByteSlice, links: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db (input : & [u8] , links : & [u8]) -> Vec < u8 > "[..]
    } else if links == b"5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90 (length: I32, capacity: I32) -> I32" {
        &b"fn llmlang_source_5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90 (length : I32 , capacity : I32) -> core :: result :: Result < I32 , LlmlangError > { Ok((|| -> i32 "[..]
    } else if links == b"557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0 (input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0 (input : & [u8] , implementation : & [u8] , contract : & [u8] , signature : & [u8] , links : & [u8]) -> Vec < u8 > "[..]
    } else if links == b"55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45 () -> U8" {
        &b"pub fn llmlang_source_55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45 () -> u8 "[..]
    } else if links == b"5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274 (input: ByteSlice, count: I32) -> I32" {
        &b"fn llmlang_source_5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274 (input : & [u8] , count : I32) -> I32 "[..]
    } else if links == b"5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f (input: ByteSlice, start: Usize, token: ByteSlice) -> Usize" {
        &b"fn llmlang_source_5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f (input : & [u8] , start : Usize , token : & [u8]) -> Usize "[..]
    } else if links == b"64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0 (input: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0 (input : & [u8]) -> Vec < u8 > "[..]
    } else if links == b"71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0 (frame: ByteSlice, implementation: ByteSlice, contract: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0 (frame : & [u8] , implementation : & [u8] , contract : & [u8]) -> Vec < u8 > "[..]
    } else if links == b"747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868 (source: ByteSlice, implementation: ByteSlice, contract: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868 (source : & [u8] , implementation : & [u8] , contract : & [u8]) -> Vec < u8 > "[..]
    } else if links == b"80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465 (input: ByteSlice, start: Usize, expected: ByteSlice) -> Usize" {
        &b"fn llmlang_source_80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465 (input : & [u8] , start : Usize , expected : & [u8]) -> Usize "[..]
    } else if links == b"8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4 (input: ByteSlice, start: Usize) -> U8" {
        &b"fn llmlang_source_8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4 (input : & [u8] , start : Usize) -> u8 "[..]
    } else if links == b"8c5b6bfe701a47abbd951de209b61b23dcd9de829aed91eaf9b18c5a3cef137b (input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_8c5b6bfe701a47abbd951de209b61b23dcd9de829aed91eaf9b18c5a3cef137b (input : & [u8] , implementation : & [u8] , contract : & [u8] , signature : & [u8] , links : & [u8]) -> Vec < u8 > "[..]
    } else if links == b"8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4 (input: ByteSlice, callee_arity: U8) -> Bool" {
        &b"fn llmlang_source_8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4 (input : & [u8] , callee_arity : u8) -> bool "[..]
    } else if links == b"a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9 (input: ByteSlice) -> U8" {
        &b"fn llmlang_source_a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9 (input : & [u8]) -> u8 "[..]
    } else if links == b"abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338 (input: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338 (input : & [u8]) -> Vec < u8 > "[..]
    } else if links == b"b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06 (input: ByteSlice, links: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06 (input : & [u8] , links : & [u8]) -> Vec < u8 > "[..]
    } else if links == b"bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3 (input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec" {
        &b"fn llmlang_source_bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3 (input : & [u8] , helper : bool , callee_arity : u8) -> Vec < u8 > "[..]
    } else if links == b"bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238 (input: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238 (input : & [u8]) -> Vec < u8 > "[..]
    } else if links == b"c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c (input: ByteSlice, offset: I32) -> I32" {
        &b"fn llmlang_source_c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c (input : & [u8] , offset : I32) -> I32 "[..]
    } else if links == b"cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1 (input: ByteSlice, start: Usize, result: \"&mut [U8]\") -> Usize" {
        &b"fn llmlang_source_cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1 (input : & [u8] , start : Usize , result : & mut [u8]) -> Usize "[..]
    } else if links == b"d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26 (input: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26 (input : & [u8]) -> Vec < u8 > "[..]
    } else if links == b"d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc (input: ByteSlice, start: Usize) -> Usize" {
        &b"fn llmlang_source_d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc (input : & [u8] , start : Usize) -> Usize "[..]
    } else if links == b"dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9 (input: ByteSlice, result: \"&mut [U8]\") -> Bool" {
        &b"fn llmlang_source_dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9 (input : & [u8] , result : & mut [u8]) -> bool "[..]
    } else if links == b"e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de (input: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de (input : & [u8]) -> Vec < u8 > "[..]
    } else if links == b"(args: LaunchArgs) -> ExitStatus" {
        &b"fn llmlang_main(args: LaunchArgs) -> ExitStatus "[..]
    } else if links == b"(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice, full: Bool) -> ByteVec" {
        &b"fn llmlang_source_6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3(input: &[u8], implementation: &[u8], contract: &[u8], signature: &[u8], links: &[u8], full: bool) -> Vec<u8> "[..]
    } else if links == b"(input: ByteSlice, source_signature: ByteSlice, implementation: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec" {
        &b"fn llmlang_source_b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af(input: &[u8], source_signature: &[u8], implementation: &[u8], signature: &[u8], links: &[u8]) -> Vec<u8> "[..]
    } else if links == b"(input: ByteSlice, links: ByteSlice) -> ByteVec" {
        &b"fn lower_authenticated_source(input: &[u8], links: &[u8]) -> Vec<u8> "[..]
    } else if links == b"(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec" {
        &b"fn projector_bytes(bytes: &[u8]) -> Vec<u8> { bytes.to_vec() }\nfn projector_append(out: &mut Vec<u8>, bytes: &[u8]) { out.extend_from_slice(bytes); }\nfn project_command_entry(input: &[u8], implementation: &[u8], contract: &[u8], signature: &[u8], links: &[u8]) -> Vec<u8> "[..]
    } else if links == b"(input: ByteSlice) -> ByteVec" {
        &b"fn lower_command_entry(input: &[u8]) -> Vec<u8> "[..]
    } else {
        return stdlib::to_vec(b"");
    };
    let mut output = stdlib::to_vec(header);
    let operands = [
        &b"call(\"5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call (\"8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4\" , \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\" , "[..],
        &b"call (\"bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3\" , \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\" , "[..],
        &b"call(\"40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\",\n        "[..],
        &b"call(\"8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"stdlib :: extend_from_slice ("[..],
        &b"I64"[..],
        &b"U64"[..],
        &b"slice::len(tokens)"[..],
        &b"slice :: len (args)"[..],
        &b"slice::len(args)"[..],
        &b"slice :: len ("[..],
        &b"bootstrap_scalar::run_frame("[..],
        &b"I32"[..],
        &b"stdlib :: io :: stdin ("[..],
        &b"stdlib :: io :: stdout ("[..],
        &b"stdlib :: io :: read ("[..],
        &b"stdlib :: io :: write_all ("[..],
        &b"call(\"6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call (\"3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5\" , \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\" , "[..],
        &b"call (\"71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0\" , \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\" , "[..],
        &b"call (\"64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0\" , \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\" , "[..],
        &b"call(\"8c5b6bfe701a47abbd951de209b61b23dcd9de829aed91eaf9b18c5a3cef137b\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"stdlib::extend_from_slice("[..],
        &b"stdlib::to_vec("[..],
        &b"slice::len("[..],
        &b"Usize"[..],
        &b"U8"[..],
        &b"call(\"d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..],
        &b"call(\"bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238\", \"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509\", "[..]
    ];
    let lowered = [
        &b"llmlang_source_5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f("[..],
        &b"llmlang_source_cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1("[..],
        &b"llmlang_source_d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc("[..],
        &b"llmlang_source_d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26("[..],
        &b"llmlang_source_abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338("[..],
        &b"llmlang_source_460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db("[..],
        &b"llmlang_source_b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06("[..],
        &b"llmlang_source_e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de("[..],
        &b"llmlang_source_085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6("[..],
        &b"llmlang_source_dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9("[..],
        &b"llmlang_source_80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465("[..],
        &b"llmlang_source_8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4("[..],
        &b"llmlang_source_b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af("[..],
        &b"llmlang_source_8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4("[..],
        &b"llmlang_source_bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3("[..],
        &b"llmlang_source_40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139("[..],
        &b"llmlang_source_c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c("[..],
        &b"llmlang_source_a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9("[..],
        &b"llmlang_source_407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690("[..],
        &b"llmlang_source_8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4("[..],
        &b"llmlang_source_bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3("[..],
        &b"llmlang_source_bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238("[..],
        &b"llmlang_source_5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90("[..],
        &b"llmlang_source_5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274("[..],
        &b"projector_append(&mut "[..],
        &b"i64"[..],
        &b"u64"[..],
        &b"tokens.len()"[..],
        &b"args.len()"[..],
        &b"args.len()"[..],
        &b"<[_]>::len("[..],
        &b"llmlang_source_55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45("[..],
        &b"i32"[..],
        &b"llmlang_source_ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1("[..],
        &b"llmlang_source_4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb("[..],
        &b"llmlang_source_b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc("[..],
        &b"llmlang_source_c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504("[..],
        &b"llmlang_source_6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3("[..],
        &b"llmlang_source_557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0("[..],
        &b"llmlang_source_3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5("[..],
        &b"llmlang_source_747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868("[..],
        &b"llmlang_source_3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5("[..],
        &b"llmlang_source_71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0("[..],
        &b"llmlang_source_64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0("[..],
        &b"llmlang_source_8c5b6bfe701a47abbd951de209b61b23dcd9de829aed91eaf9b18c5a3cef137b("[..],
        &b"llmlang_source_820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1("[..],
        &b"projector_append(&mut "[..],
        &b"projector_bytes("[..],
        &b"<[_]>::len("[..],
        &b"usize"[..],
        &b"u8"[..],
        &b"crate::field_end("[..],
        &b"crate::lower_command_entry("[..]
    ];
    let length = slice::len(input);
    let mut cursor: Usize = 0;
    let mut unchanged: Usize = 0;
    while cursor < length {
        let byte = input[cursor];
        if byte == 47 && cursor + 1 < length && input[cursor + 1] == 47 {
            cursor += 2;
            while cursor < length && input[cursor] != 10 {
                cursor += 1;
            }
            continue;
        }
        if byte == b'"' || byte == 39 {
            cursor += 1;
            while cursor < length && input[cursor] != byte {
                if input[cursor] == b'\\' {
                    cursor += 1;
                    if cursor == length {
                        return stdlib::to_vec(b"");
                    }
                }
                cursor += 1;
            }
            if cursor == length {
                return stdlib::to_vec(b"");
            }
            cursor += 1;
            continue;
        }
        let mut slot: Usize = 0;
        let count = slice::len(&operands[..]);
        while slot < count {
            let prefix = operands[slot];
            let width = slice::len(prefix);
            if width <= length - cursor && &input[cursor..cursor + width] == prefix {
                stdlib::extend_from_slice(output, &input[unchanged..cursor]);
                stdlib::extend_from_slice(output, lowered[slot]);
                cursor += width;
                unchanged = cursor;
                break;
            }
            slot += 1;
        }
        if slot == count {
            cursor += 1;
        }
    }
    stdlib::extend_from_slice(output, &input[unchanged..length]);
    if links == b"40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139 (index: I32) -> I32" || links == b"5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90 (length: I32, capacity: I32) -> I32" {
        stdlib::extend_from_slice(output, b")()) }");
    }
    output
}
