//! Exact v9-v11 floating-point and integer widening bindings in published builtin archives.
//!
//! Project packages have no calls to these exports. Custom packages must
//! switch to the corresponding libm::from_*_f80 function before upgrading.

pub(super) fn raw_wrapper(implementation: &str, body: &str) -> bool {
    matches!(
        (body, implementation),
        (
            "{ builtin__from_e4m3fn_f80(value) }",
            "716bcbb32a96f3d4f9117f4c73cd616600616baf072ca38c62611777bd73abdb"
                | "aa61e864e7b86de30e9516ea15b286cdaab284e56d223c3ee5b5ad54a3ac396a"
                | "3baf2f2abed3d32e09aa7d6a9c32bdf95fb40ee57b5fe63c84fe9a52fe3b340d",
        ) | (
            "{ builtin__from_e5m2_f80(value) }",
            "44c693687f8e8a91fba70d8c27a93d07ae7df0335044049e0229700b239886c1"
                | "70486552291ca0463bd25265d656894fda7585342c925b8bd1b337fb84144b39"
                | "c65210dd650506a779f9426ce27c391b6d3fbe584b041b3e376fca5ce1dfb226",
        ) | (
            "{ builtin__from_f16_f80(value) }",
            "76e23a310a162bed9ca6c015849469b28db4ecf2e9d217c45cf74168be99069d"
                | "e8ac2de19b94cbf80dd96efa5f220ecc579dd7456accc835896872d157098c2a"
                | "c35443079ffb5dad848ae0549fe84cfa1e3b898a7a2dbd121f1f6c0c9d4d1e24",
        ) | (
            "{ builtin__from_f32_f80(value) }",
            "237d9cea4867f105f732249e8923520b5187357d2d105a90c33239c71bbc9eff"
                | "2de75513bdcb10325a19b53217282aebee92b238748d130afbb90db4b0c5da9e"
                | "b301225e7c6f8c7965f0c4fd496933c709fcda35f6c1da853b6bb5dd13fe1fa6",
        ) | (
            "{ builtin__from_f64_f80(value) }",
            "e98fe9ba4b5bd5a4489852b59427d0ba641b01b85995f3984590c63080b9dd5f"
                | "6b082ebaecaacf06f201dec51e64e31681b4be379e838e99792d6e21300eb2a0"
                | "d76b0f4120a8680622fc097ffaac4dcbd13fa4c668667973f01692381fa3db40",
        ) | (
            "{ builtin__from_i16_f80(value) }",
            "134b008119a93b2e1617ecf59a4efb80e3eb5c3fc6fcafe9132926b169f065a0"
                | "14b6f6d718c0ab0285b2967042bd60b2edefd48f863df17e51ff2abdb5355638"
                | "115d8bc7c43a5b06f5c4e2f526fbf0fa2fa210e7b3c024b9a5c3bdc8b830ad36",
        ) | (
            "{ builtin__from_i32_f80(value) }",
            "34800db7fbd98bba17da7ff61a3e8b0885538f75d269eebf5350118f1ce10860"
                | "9aa6b4568e7bdf159ec732fed5837b074f9b803b562597b2d1879a1ebbc281de"
                | "b9447b4a5d95902181859b1c1e4c1593cc572373c1c60f3e306589753dacf9eb",
        ) | (
            "{ builtin__from_i64_f80(value) }",
            "f5de3bbf31db2ad515a6e0b656ce64cd809ac958f0ad713c07d6bd2166e0d28d"
                | "4787998efb4b17e9182cb67b8e8f97ba76a395c00655fbc44300531b26fb68ba"
                | "e195b14534a3e9d136d1c060494e444d0f2577ca4b00a844fc8d3baaf10182ba",
        ) | (
            "{ builtin__from_i8_f80(value) }",
            "c9abd18cf3d2c6cc04d7d2d1825af09f135eb5902caaf7ddd38a50a1d592cca7"
                | "0d5a994793198787454355aa1e8e69b75fb4f722e15c1e64eeb1803b308115e9"
                | "8f2671c99a2cba7f84825c522f1d97526842faa6600d3f8f02fa94ec4657109b",
        ) | (
            "{ builtin__from_u16_f80(value) }",
            "c92c685834de5fe3214c7861f45a9457132b50eb809294d59ef8e0aadceb2c7f"
                | "d48a72e4923bf22825913b7b8cd637621ee242b9e359b627f9bef70015d3f109",
        ) | (
            "{ builtin__from_u32_f80(value) }",
            "3614087bec1fa8f25a83a340cc4cd4cf6308818c3a0aa297c7f07352d7b4f3f0"
                | "93dc6ea87126b9f1380a350d205425bec8c6707dbf2eccedcf0990947136e714",
        ) | (
            "{ builtin__from_u64_f80(value) }",
            "3326232b0d941d6e5133d0a110ea062f071f0e5f09b5132afe5d22bc51324b61"
                | "a13754638594f23617eab41b60552085cf3bfa432d0d8ee41922be11dd9c43ec",
        ) | (
            "{ builtin__from_u8_f80(value) }",
            "b074cc11d8442ac3b223da769b6736bb72b494e949c7d98c8732e5d02df31e27"
                | "b00634211603f14463ebf13b49dddd9cf44b3fd292cef857d4eb2277b16bb40d",
        ) | (
            "{ builtin__from_ui16_f80(value) }",
            "376eb32ff38f972298f66fb1fa40f7fd165fcf4a2b9932a7c9ca8ba8b98a8302",
        ) | (
            "{ builtin__from_ui32_f80(value) }",
            "8522f9240081849b57c068cf4689e907c273dc38815fe238b28898413c8fe5d2",
        ) | (
            "{ builtin__from_ui64_f80(value) }",
            "e7592e95f993235e3e07a736d6068d5147eef7663c0dea82ca793de8075fcc6b",
        ) | (
            "{ builtin__from_ui8_f80(value) }",
            "22b51b120fe80cf844b7b790a67459a85f2b412b21fb22ee4a3bdf6df4f8a71e",
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authenticates_the_archived_body_as_well_as_its_implementation_id() {
        let archived = "e98fe9ba4b5bd5a4489852b59427d0ba641b01b85995f3984590c63080b9dd5f";
        assert!(raw_wrapper(archived, "{ builtin__from_f64_f80(value) }"));
        assert!(!raw_wrapper(archived, "{ builtin__from_f32_f80(value) }"));
        assert!(!raw_wrapper(
            "unrecognized",
            "{ builtin__from_f64_f80(value) }"
        ));

        let old_unsigned = "e7592e95f993235e3e07a736d6068d5147eef7663c0dea82ca793de8075fcc6b";
        let unsigned = "3326232b0d941d6e5133d0a110ea062f071f0e5f09b5132afe5d22bc51324b61";
        assert!(raw_wrapper(old_unsigned, "{ builtin__from_ui64_f80(value) }"));
        assert!(raw_wrapper(unsigned, "{ builtin__from_u64_f80(value) }"));
        assert!(!raw_wrapper(old_unsigned, "{ builtin__from_u64_f80(value) }"));
        assert!(!raw_wrapper(unsigned, "{ builtin__from_ui64_f80(value) }"));
        assert!(!raw_wrapper(unsigned, "{ builtin__to_u64_f80(value) }"));
        assert!(!raw_wrapper(unsigned, "{ builtin__try_to_u64_f80(value) }"));
    }
}
