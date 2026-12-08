// Exact link adapter for the regenerated v24 helper. The retained callee is
// supplied by the explicitly pinned Stage 0 build of the same package.

fn llmlang_source_557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0(
    input: &[u8], implementation: &[u8], contract: &[u8], signature: &[u8], links: &[u8],
) -> Vec<u8> {
    regenerated_v24::project(input, implementation, contract, signature, links)
}

mod regenerated_v24 {
    fn call(
        callee: &str, contract_pin: &str, body: &[u8], source_signature: &[u8],
        implementation: &[u8], signature: &[u8], links: &[u8],
    ) -> Vec<u8> {
        if callee != "b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af"
            || contract_pin != "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
        {
            return Vec::new();
        }
        super::llmlang_source_b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af(
            body, source_signature, implementation, signature, links,
        )
    }

    pub(super) fn project(
        input: &[u8], implementation: &[u8], contract: &[u8], signature: &[u8], links: &[u8],
    ) -> Vec<u8> {
        project_command_entry(input, implementation, contract, signature, links)
    }

    // @REGENERATED_557E@
}
