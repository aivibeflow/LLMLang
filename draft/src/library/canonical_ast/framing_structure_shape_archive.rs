//! Closed archive comparison for ordered structure member material.

use super::{DirectCall, AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT as EMPTY};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "framing_structure_shape_archive_comparison";
pub const PROVIDER: &str = "ac8883388387438586d43ffdf1d6ab50231e77fefd8ca85e1fad7252c553d65c";

/// Exact portable vector implementations and their archived requirements.
pub const VECTORS: [(&str, &str, &str); 3] = [
    (
        "stdlib.to_vec",
        "5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832",
        "77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f",
    ),
    (
        "stdlib.extend_from_slice",
        "729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1",
        "c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c",
    ),
    (
        "stdlib.push_value",
        "9ec49a7e4d5c1fc2c79604042ec41ba723a9532a66b01eb0d360fc1accaa23b5",
        "75b2cd30fae106516f98523cf2cdf25bd7cb979ce0a1737a66ac4f9585916f37",
    ),
];

fn comparison_body() -> Value {
    let provider = DirectCall {
        impl_hash: PROVIDER.into(),
        required_contract_hash: EMPTY.into(),
    };
    let [(clone_name, clone, clone_contract), (append_name, append, append_contract), (push_name, push, push_contract)] =
        VECTORS;
    json!({"encoding_version":AST_ENCODING_VERSION,"body":{
        "kind":KIND,
        "signature":"(members: ByteSlice, expected_type: ByteSlice) -> ByteVec",
        "vectors":{
            "clone":{"name":clone_name,"impl_hash":clone,"required_contract_hash":clone_contract},
            "append":{"name":append_name,"impl_hash":append,"required_contract_hash":append_contract},
            "push":{"name":push_name,"impl_hash":push,"required_contract_hash":push_contract}
        },
        "provider":provider,
        "ordered_calls":[
            {"owned_material":[{"clone":b"[\"struct\","},{"append":"shared_members"},{"push":b']'}],
             "domain":b"llmlang-structure-shape/v1","result":"shape"},
            {"owned_material":[{"clone":b"[\""},{"append":"shared_shape"},{"append":b"\","},
                               {"append":"shared_members"},{"push":b']'}],
             "domain":b"llmlang-structure-type/v2","result":"type_hash"}
        ],
        "provider_material_argument":"shared_entire_current_material",
        "compare":{"left":"shared_entire_type_hash","right":"shared_entire_expected_type"},
        "return":{"equal":"owned_shape","different":"new_empty_vector"}
    }})
}

/// Require both complete byte builders, the exact provider and the result gate.
pub fn project(source: &Block) -> Result<Value> {
    let expected: Block = parse_quote! {
        {
            let mut material = stdlib::to_vec(&b"[\"struct\","[..]);
            stdlib::extend_from_slice(material, members);
            stdlib::push_value(material, b']');
            let shape = call(#PROVIDER, #EMPTY, &b"llmlang-structure-shape/v1"[..], &material[..]);
            let mut material = stdlib::to_vec(&b"[\""[..]);
            stdlib::extend_from_slice(material, &shape[..]);
            stdlib::extend_from_slice(material, b"\",");
            stdlib::extend_from_slice(material, members);
            stdlib::push_value(material, b']');
            let type_hash = call(#PROVIDER, #EMPTY, &b"llmlang-structure-type/v2"[..], &material[..]);
            if &type_hash[..] != expected_type { return stdlib::to_vec(&b""[..]); }
            shape
        }
    };
    if source.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived structure shape material"));
    }
    Ok(comparison_body())
}

/// Decode only the closed archive comparison.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body();
    if *ast != expected {
        return Err(invalid("noncanonical archived structure shape comparison"));
    }
    Ok(expected)
}
