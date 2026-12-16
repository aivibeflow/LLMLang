// Exact archive metadata processed as byte inputs by the dispatchers.
use super::command_dispatch::Metadata;

pub(super) const PLATFORM_PIN: &[u8] =
    b"b1deebc6be8ed05309aa9b255bc7189d03c77e638605d46f1c622f37aa29db37";
pub(super) const EXPECTED_LINKS: &[u8] = b"d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c";
pub(super) const FAST: &[&[u8]] = &[
    b"b1deebc6be8ed05309aa9b255bc7189d03c77e638605d46f1c622f37aa29db37",
    b"d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc",
    b"abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338",
    b"8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4",
    b"a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9",
    b"d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26",
    b"64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0",
    b"407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690",
    b"3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5",
    b"f44536836c8f7fc68d4860771312e6db07f6774a4ddd5e5a5dcd391b0caefaae",
    b"5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f",
    b"80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465",
    b"cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1",
    b"460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db",
    b"b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06",
    b"dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9",
    b"e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de",
    b"085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6",
    b"71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0",
    b"747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868",
];
pub(super) const ROWS: &[Metadata] = &[
    Metadata { implementation: b"b1deebc6be8ed05309aa9b255bc7189d03c77e638605d46f1c622f37aa29db37", source_signature: b"(args: LaunchArgs) -> ExitStatus", signature: b"db81768e3d6e813f315bc28fb67fa8909a31cbbfdd7f181ddf5d7b968f63159d", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc", source_signature: b"(input: ByteSlice, start: Usize) -> Usize", signature: b"6121931ff48bc84a61d2112fc1c9f15a84833e5cdd1c0beba44aa5454b336585", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338", source_signature: b"(input: ByteSlice) -> ByteVec", signature: b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f", source_signature: b"(input: ByteSlice, start: Usize, token: ByteSlice) -> Usize", signature: b"383c79c6720b77120dee63c21b27b1b4ca0d89fbc854a8e39d25dcf6d595e999", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465", source_signature: b"(input: ByteSlice, start: Usize, expected: ByteSlice) -> Usize", signature: b"b65bd87576b56e8e4c4add79ebf2339745874bb2c56504f8ec43ff544f94125f", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1", source_signature: b"(input: ByteSlice, start: Usize, result: \"&mut [U8]\") -> Usize", signature: b"19406f536b6f06a18f44813d1057eb5407c5050f5a2941e396441bf35d368845", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4", source_signature: b"(input: ByteSlice, start: Usize) -> U8", signature: b"e9737d97e5711b93bb9bbdf1017442bd469197847a89ac41e57ed0efc8fbe3e6", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9", source_signature: b"(input: ByteSlice) -> U8", signature: b"d4759e6aaf91a12e1a979067ac3fd110e9fb09f83456b08a746e022d2e63a209", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db", source_signature: b"(input: ByteSlice, links: ByteSlice) -> ByteVec", signature: b"aa692fb90f330a226df6c99df76f001d692f21f6b4b58f7cfbd1a3faee5b41f5", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06", source_signature: b"(input: ByteSlice, links: ByteSlice) -> ByteVec", signature: b"aa692fb90f330a226df6c99df76f001d692f21f6b4b58f7cfbd1a3faee5b41f5", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9", source_signature: b"(input: ByteSlice, result: \"&mut [U8]\") -> Bool", signature: b"0d53421d29b0c1803633892ce957c782170b5d04eab88082aaebb70246fb8101", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de", source_signature: b"(input: ByteSlice) -> ByteVec", signature: b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6", source_signature: b"(input: ByteSlice) -> ByteVec", signature: b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0", source_signature: b"(frame: ByteSlice, implementation: ByteSlice, contract: ByteSlice) -> ByteVec", signature: b"3dca43e6820db208e19bf26aa4c41d82a2e4b43db496ddd1b48145886cb73b84", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868", source_signature: b"(source: ByteSlice, implementation: ByteSlice, contract: ByteSlice) -> ByteVec", signature: b"e871babd0cd392c1fb91ab2579242d84feceab67567af3152cf2745ea3e366a6", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26", source_signature: b"(input: ByteSlice) -> ByteVec", signature: b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0", source_signature: b"(input: ByteSlice) -> ByteVec", signature: b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690", source_signature: b"(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, result: \"&mut [U8]\") -> Bool", signature: b"a4bb24bbfe4f2e76d73db2ddb130004a7cd912f15879f92221fa48160b2aa880", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5", source_signature: b"(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, source_mode: U8, links: ByteSlice) -> ByteVec", signature: b"0b278535301d983e02c18b5d1786248d2246c59c4988b98329a8dbe9ee35d546", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
    Metadata { implementation: b"f44536836c8f7fc68d4860771312e6db07f6774a4ddd5e5a5dcd391b0caefaae", source_signature: b"(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec", signature: b"c6e8084a63736d84ef835807d674ef4efa90233aeec767b0a4e60f203b16f88a", contract: b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" },
];
