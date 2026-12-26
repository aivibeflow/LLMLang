//! Exact canonical comparison of the archived hosted argv echo.

use super::{
    bootstrap_stdio::Provider, framing_stdout, AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT,
};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "argv_echo_archive_comparison";
pub const JOIN: &str = "f27ec01958eefb6b9f4bfe21d502d8abeffcc4e9abc5a81b462fdb6bab4efc7c";
pub const PUSH: &str = "9ec49a7e4d5c1fc2c79604042ec41ba723a9532a66b01eb0d360fc1accaa23b5";

const VERSION: &str = "252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1";
const SNAPSHOT: &str = "eee98608ddb8b3ee84c2617287605ecc103c93b2fb2907688598dc752a1e1b2f";

fn expected_providers() -> [Provider; 4] {
    [
        (
            "stdlib.join",
            "eb087fa201008c07a6dc2193ccc32cca7c3a08a28ff02dec2a840811a7b1cded",
            "070c156f91d0bac6fac27fc732803da54448cc2a6baa106bef84edf34728396c",
            "88adb4154cfc3ed4da8c04f7565485f2e2f00db40c0f044625be1dfcad10dc62",
            JOIN,
        ),
        (
            "stdlib.push_value",
            "5b1700b04b2d346eb054088558750dfae2d266a2fe2178129f5dfa68f5af2c8b",
            "75b2cd30fae106516f98523cf2cdf25bd7cb979ce0a1737a66ac4f9585916f37",
            "ce24e1f1be9278e71215da70f87cd544b29f9f68b4fd8c489ec4af59b2e6f8b8",
            PUSH,
        ),
        (
            "stdlib.io.stdout",
            "dfe2932b86bc1bb8def8ab67c371bbc0543e87ac3f3d04070d024ec6b89e88aa",
            BOOTSTRAP_LENGTH_CONTRACT,
            "44b786f36d8032fd152ca9bb85da8620c77b0d5653af0e6c9bb2765708b8d9d0",
            framing_stdout::STDOUT,
        ),
        (
            "stdlib.io.write_all",
            "22cd7dfd4d2ce3007711aa83f67f71b9dd2f3b9d9764a1042fd3e23af05c9079",
            BOOTSTRAP_LENGTH_CONTRACT,
            "e0d017fe3c3759e78280b0c2dbcd34ccbc4b73ff8072975527d17da9325e1ef4",
            framing_stdout::WRITE_ALL,
        ),
    ]
    .map(
        |(name, interface, contract, signature, implementation)| Provider {
            version_hash: VERSION.into(),
            snapshot_id: SNAPSHOT.into(),
            qualified_interface: name.into(),
            interface_hash: interface.into(),
            required_contract_hash: contract.into(),
            function_signature_hash: signature.into(),
            implementation_hash: implementation.into(),
        },
    )
}

/// Encode the byte-preserving argument policy, output construction and owned stdout paths.
pub fn comparison_body(providers: &[Provider; 4]) -> Result<Value> {
    if *providers != expected_providers() {
        return Err(invalid("changed archived argv echo providers"));
    }
    Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": KIND,
        "target": {"arch":"x86_64","os":"linux"},
        "signature": "(args: LaunchArgs) -> ExitStatus",
        "argv": {"skip_program_name":true,"conversion":"unix_os_bytes","order":"preserve"},
        "join": {"provider":providers[0],"arguments":["shared_argv", "space_byte"],"separator":b' '},
        "append": {"provider":providers[1],"arguments":["exclusive_output", "newline_byte"],"byte":b'\n'},
        "acquisition": {"provider":providers[2],"success":"bind_owned_stdout","error_status":1},
        "write": {"provider":providers[3],"arguments":["exclusive_stdout", "shared_complete_output"],
                  "success_status":0,"error_status":1},
        "cleanup": {"record":framing_stdout::FILE,"implementation":framing_stdout::CLEANUP,
                    "scope":"after_successful_acquisition"}
    }}))
}

/// Check every authored operation of the shipped entry.
pub fn project(source: &str, providers: &[Provider; 4]) -> Result<Value> {
    let expected: Block = parse_quote!({
        let mut output = stdlib::join(args, b' ');
        stdlib::push_value(output, b'\n');
        let mut stream = match stdlib::io::stdout() {
            Ok(file) => file,
            Err(_) => return 1,
        };
        match stdlib::io::write_all(&mut stream, &output[..]) {
            Ok(()) => 0,
            Err(_) => 1,
        }
    });
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived argv echo source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived argv echo source"));
    }
    comparison_body(providers)
}

/// Decode only this complete comparison shape.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body(&expected_providers())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived argv echo body"));
    }
    Ok(expected)
}
