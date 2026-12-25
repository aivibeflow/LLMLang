//! Closed, comparison-only encodings of seven published framing bodies.
//! Each seal commits to the entire canonical postorder tree, signature
//! types and references. No implementation key, source digest or seal is
//! accepted as a substitute for the tree. The semantic hash has a separate
//! domain and is computed by the ordinary BodyHash encoder.
use crate::{invalid, Result};
use serde_json::Value;
use std::collections::BTreeSet;

pub(crate) const KIND: &str = "framing_program_archive_comparison";

const STRUCTURES: [&str; 7] = [
    "6bde8b03dffc452b4d3babcf5a62027627364a00380e20374079a1c0a057b405",
    "ca4ea298e697a385adccfa9ca2b6501b54eb49d82b2661489209fe447908e037",
    "9d5fd0e8dc0dcbe74c5cce08b4f13861e031949b042103b8c435b344d1559e2f",
    "fae4d27453869f83e1bdf25feec8653f32eaa26050467a1c4a9bb21535d39983",
    "8e1d5b35f9bf5e6c782a5b04772f4ecd9d4691f221d52f07a9b165f9125fb697",
    "11e3992530e86ea51da9f8150ce398eeb472baf343a9d152afba43011bb6047a",
    "e578a1d700fae6a4e725b3601bb25bce1433a62773efa8d4c17b1a2b7702fd31",
];

pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let bad = || invalid("changed archived framing program");
    let seal = crate::semantic_identity::identity("llmlang-archived-framing-structure/v1", ast)?;
    if !STRUCTURES.contains(&seal.as_str()) {
        return Err(bad());
    }
    let body = &ast["body"];
    let nodes = body["nodes"].as_array().ok_or_else(bad)?;
    let calls = body["calls"].as_object().ok_or_else(bad)?;
    let mut used = BTreeSet::new();
    if ast["encoding_version"] != super::AST_ENCODING_VERSION
        || body["root"].as_u64() != Some(nodes.len() as u64 - 1)
        || nodes.last().ok_or_else(bad)?[0] != "block"
    {
        return Err(bad());
    }
    // Every direct call carries both exact pins. Imported calls use the
    // interface requirement, independent of the selected Linux provider.
    for (index, node) in nodes.iter().enumerate() {
        if node[0] != "invoke" {
            continue;
        }
        let args = node[2].as_array().ok_or_else(bad)?;
        let pin = |n: usize| -> Result<&str> {
            let at = args.get(n).and_then(Value::as_u64).ok_or_else(bad)? as usize;
            if at >= index || nodes[at][0] != "string" {
                return Err(bad());
            }
            let value = nodes[at][1].as_str().ok_or_else(bad)?;
            crate::check_hash(value)?;
            Ok(value)
        };
        match node[1].as_str().ok_or_else(bad)? {
            "slice::len" if args.len() == 1 => {}
            "call" => {
                let id = pin(0)?;
                let reference = calls.get(id).ok_or_else(bad)?;
                if reference["required_contract_hash"] != pin(1)? {
                    return Err(bad());
                }
                crate::check_hash(reference["function_signature_hash"].as_str().ok_or_else(bad)?)?;
                used.insert(id.to_owned());
            }
            path if path.starts_with("stdlib::") => {
                let name = path.replace("::", ".");
                let reference: super::PackageCall =
                    serde_json::from_value(calls.get(&name).ok_or_else(bad)?.clone())?;
                reference.validate()?;
                if reference.qualified_interface != name
                    || reference.required_interface_hash != crate::semantic_identity::interface_hash(
                        &name, &reference.required_contract_hash, &reference.function_signature_hash,
                    )?
                {
                    return Err(bad());
                }
                used.insert(name);
            }
            _ => return Err(bad()),
        }
    }
    if used.len() != calls.len() {
        return Err(bad());
    }
    Ok(ast.clone())
}
