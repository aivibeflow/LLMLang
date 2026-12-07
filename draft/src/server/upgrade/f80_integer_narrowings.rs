//! Exact v9-v11 F80 to integer bindings in published builtin archives.
//!
//! Published packages do not call these exports. Update custom callers to
//! the corresponding libm interfaces before upgrading.

pub(super) fn raw_wrapper(implementation: &str, body: &str) -> bool {
    matches!(
        (body, implementation),
        (
            "{ builtin__to_i16_f80(value) }",
            "1f9e7c3b892b1babde2ac8f98562ae6032a95c3df863f67678069d61d5b3de6e"
                | "9266a41e1b6d31239eb2f0e6622745dd1cdbd518a8abd637398824bf3c2f4844"
                | "cc99eb48983b08fe2b54bd275c2b17843f652686a286b9fbfbd98e6deca26bd6",
        ) | (
            "{ builtin__to_i32_f80(value) }",
            "b5d90b2d90db8c39ada077fc1d9359dad255fb7080e207602866cb89cee787d3"
                | "b52f0652b8a76895b658d891b75950aaf444d048c6b5ad4f10bd4d4229ef965a"
                | "c23351aa46fd3ae68c701e20b3d3b319148033a65fd667bf4b759bcf8fe8be27",
        ) | (
            "{ builtin__to_i64_f80(value) }",
            "bcc73c2fccc3d151b4030954bdbd88cd5b2258483ad9b08c212131d3db9530e1"
                | "680779ca67d01941258ad74a76928cdb016e6fe69a24372f87e1e14d0918cd03"
                | "b9151a4bf6fc52d568e9d7b5d21b726b3b93857a378669d60873e976c224fd02",
        ) | (
            "{ builtin__to_i8_f80(value) }",
            "9153acd2798c368b35384a90fb641b06325d248210ca70e9b77ebca26af7e0b3"
                | "5426fc720edf080a57db6c908e07376158b9477f74d431b61c54f009cabada2d"
                | "e0a1905a61067e2da6e7ace05ebeec1b7d25e59c1afbbe1ae17a007ca5d95855",
        ) | (
            "{ builtin__to_u16_f80(value) }",
            "fd0492245c9e6b835d59e29f647ba4231386ad9e12f49f1efb1f12d976d8a791"
                | "00f52ddcf1e4ba431d1ae5b8642e315187526d1ed564455ae2fc46640396fdcb",
        ) | (
            "{ builtin__to_u32_f80(value) }",
            "8d0ccd45d0b555d972b76740e7b268d8045f40ed0db4a0b61e841f7ac1f7c284"
                | "2c20ba08e7cd5f66441a36aa11488b4160ce4cc14bd9e44515b1600f15219299",
        ) | (
            "{ builtin__to_u64_f80(value) }",
            "68eae624b2c5314cec6ca5db70f165933bafc7d582087f60680ba400bcbc86a8"
                | "958735b73a2e9804f7e1a46237048e336d52e7e29e96b41c2d16677288128ddd",
        ) | (
            "{ builtin__to_u8_f80(value) }",
            "f045a2243b8bf9c45047a3f9fd7603c7ad416189ac320e2272f3de12aca903de"
                | "f30194fae2c5c32ec9382659de3522ab7dce8d6e66629995c885e7281634523b",
        ) | (
            "{ builtin__to_ui16_f80(value) }",
            "9df2a0ebd8e3facbc127111dafa83d51d7ed67088d909f639600c74d79b155e4",
        ) | (
            "{ builtin__to_ui32_f80(value) }",
            "e75615a9b8b83124a940f3da4f7e5f1c6786c3b57f8a9670fc0f8544154079a7",
        ) | (
            "{ builtin__to_ui64_f80(value) }",
            "29b6b06c6470603395c71b1406eece260ba7b728bf90d17fdd70a7e1f884d9e6",
        ) | (
            "{ builtin__to_ui8_f80(value) }",
            "d4aea8bb4ed673e821b63df14f1eedb1314d0cd30db2eb138f9e91a2caf228ed",
        ) | (
            "{ builtin__try_to_i16_f80(value) }",
            "8b378e8ccdbe068dcac192a2215c9ad42e3e64a4ab1c0ed0b57f79631c14455e"
                | "2b6eb2076c15d4fe0a9ba37c06a00b3a8f127b5dadeb4efab30d99eae43e1d3f"
                | "63f1bf44a842f9316313489fe2911f81b67635381aae7927b2a14745465b4df8",
        ) | (
            "{ builtin__try_to_i32_f80(value) }",
            "7170185740aa4387355ea34eb48eccd0360ddf99d03715ee03aab0db4f29d5d0"
                | "1ee2753cfc36843be98cbd9ccb8d5e76aa7f9a48dc6786bc03ca9bcd12f20021"
                | "4853438a6c2b9abe78343b03e09c9b794472562187072ec156f30b8e3b5cbdae",
        ) | (
            "{ builtin__try_to_i64_f80(value) }",
            "e2daf933af27bd981fe919d5247214899f78ff69aff486f07ed8833e73d03e9e"
                | "0dabf5562b84fc051551d869cae8e8257bce44e97174e68170d42134d7a94f7d"
                | "04b23c8a89e9fca1d314a4dec11e604be3baae81ff9b747e0d45eb6999f85f00",
        ) | (
            "{ builtin__try_to_i8_f80(value) }",
            "1560d665508494d6bc198a16a1db0666c3a9e1ef77bad2baa0ab6ac50fcb66ff"
                | "7a0937cd2534133caab8ba9f6d7d2bb0368d9ecb7956b6fe701cf0e6647aa3f3"
                | "220ccb0cc19906a4455b229cc3e2375f044c8f15b0bff11dd62ff37d09c302ac",
        ) | (
            "{ builtin__try_to_u16_f80(value) }",
            "696e3ec9f392671fc47ea92775328bf9a94d057bc287f37eeda4acb3f5cefcc2"
                | "02aaf283bafe16ca1643ac42ea11aee3035a6096bb794c4ecbfe1e63af2129c4",
        ) | (
            "{ builtin__try_to_u32_f80(value) }",
            "37ed2685fab43978b570d0be032422191bdab4a7a48485f3d786bedee3ef7f70"
                | "ad4a410692944b1f3dd159284f25caff106903c4b618f70c6588213b0c86944d",
        ) | (
            "{ builtin__try_to_u64_f80(value) }",
            "46d8de3e68503a1821ff50f91228a1a0b41509dbcdbc485a7008f66dde570dd0"
                | "5ebb17292de6e3565a804bc2c8a56069260baa5491074c7a41f55244e75cbf02",
        ) | (
            "{ builtin__try_to_u8_f80(value) }",
            "fb9471e72ac2f7478e542dba555c2f5c23f1c31b954843c971c317b4a58eb1e1"
                | "be8398b2ac28ba1d05001e4f33c951fb213fb69dde25347194c2fa01d55f1c89",
        ) | (
            "{ builtin__try_to_ui16_f80(value) }",
            "aa8002fb98695d6f9be7368e1d94729663c9a07722ebdbb5bca66d3abaed67a6",
        ) | (
            "{ builtin__try_to_ui32_f80(value) }",
            "46ea6da11839e2a5060e0c2a567f22fea464313092b83aa914b91af2b0b8c67e",
        ) | (
            "{ builtin__try_to_ui64_f80(value) }",
            "0511425d2fce34ff7fba892f7d85495c365640f4c3f038ec04c61660312f26e7",
        ) | (
            "{ builtin__try_to_ui8_f80(value) }",
            "54647da933371a1fb1a032c412b5e9cf25d897ff768c99bf9ede9761653ad68e",
        )
    )
}
