//! Authenticate and replay the published integral F80 bindings.

const SOURCE: &str = include_str!("f80_integral.llm");

struct HistoricalMode {
    name: &'static str,
    mode: &'static str,
    builtin: &'static [&'static str],
    libm: &'static [&'static str],
}

// The F80, unsigned and SIMD editions have distinct implementation identities.
const MODES: [HistoricalMode; 4] = [
    HistoricalMode {
        name: "round_ties_even", mode: "0",
        builtin: &[
            "21082a0ae1f1f3ceb3633714ccc997d13860562d89c0b4e1ce5a1aeee26e5d5b",
            "42ee5cf4388316ceeabd52664694af9ec18334afef0a908c7786978fa5159ef7",
            "dd077300f992b8e612c998e075028acedfabcdfccf5b06c612eb664e7a5d5f3c",
        ],
        libm: &[
            "aa33712f618fee5e401011e85ac9ea28ccecc90b3892897da4b93fb671b4bcae",
            "db99e575a848bb8e1a6b67d35c31b9fd88605af49d2760802be530c117293586",
            "f4962fbae59e12728e063d0b3db23347e91f1f1ef41db320faca3a125d81029a",
        ],
    },
    HistoricalMode {
        name: "floor", mode: "1",
        builtin: &[
            "3e2408133005689db29f0915900f409ba11858c510fcc64a6de85e06361519fb",
            "58f2bc62e0ce696640af2c11efb0ae44d36f3d52260f4a91a343a02a29d7690b",
            "f93b1151e83485babaf0dc433232c94b4e34a10efe60a8cb1c5e35bcc1109e70",
        ],
        libm: &[
            "17801413fba57aa336c74728cc6e5d2041e238f5ee207a5cd6444ad33440716d",
            "47d4fbd4700c70ea044ea1577b0f7ad5e642bbaf95f2641ca347122e0349f146",
            "ab9983f38031f50eb643a987b43a8244526aab90dc86b6654d1b218118da833a",
        ],
    },
    HistoricalMode {
        name: "ceil", mode: "2",
        builtin: &[
            "5d864e789150e83bd8d671cd98445af81ea1f207abe34a55849a9de0ed9ce46f",
            "85186b6553a84916e2fbdcafb0a2341999cde681fd900403af85ef51db50c214",
            "91c71b8ce065c195969bc15c171a3aff67458f26e4874ec2a3af951f03549c27",
        ],
        libm: &[
            "56dea9178a1ff5ce7fc45181d96157ba6179b46b50b0c27d8dd4b35af8b6b46e",
            "5ce790666f6786b4b7b28022b294fdc0f96bc5fc7f60099e0ac7277c7033ae40",
            "84c4890b323bd773cd4feac74db7ffa71b205711a471be7aae5cc7c259ea5cad",
        ],
    },
    HistoricalMode {
        name: "trunc", mode: "3",
        builtin: &[
            "852f809f719daa5e810ccad508c9e8ceea3e18ad9831a98257aff68ad1183bd4",
            "b620c1213ef155c35d65609b064f5cb91d031fb3d3de29c8dcb013bf8af3e820",
            "e1a277236bd0d7c6a47132d63f9c863a3c6b323c5de49b4f5be52d0212705b13",
        ],
        libm: &[
            "180f6324b4160c7b23084ae5b4adcf434fae9982a49d556b6f3037ab1c5c50bb",
            "a39f003cae494f34de9d738bd7303c9371b487b11f72d1c6d7ee994a23e8c5a4",
            "fa86375ef3375778723f1823394371a013e3539c43f25e99e7ea4280a48dc6d9",
        ],
    },
];

pub(super) fn raw_wrapper(implementation: &str, body: &str) -> bool {
    MODES.iter().any(|mode| mode.builtin.contains(&implementation)
        && body == format!("{{ builtin__{}_f80(value) }}", mode.name))
}

pub(super) fn rewrite(implementation: &str, body: &str) -> Option<String> {
    MODES.iter().find(|mode| mode.libm.contains(&implementation)
        && body == format!("{{ builtin::{}_f80(value) }}", mode.name))
        .map(|mode| SOURCE.trim().replace("__MODE__", mode.mode))
}
