//! Exact v9-v11 F80 widening bindings in published builtin archives.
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
    }
}
