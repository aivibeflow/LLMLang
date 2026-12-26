//! Static instructions only. Prompt retrieval takes no workspace arguments,
//! reads no user content and grants no additional authoring capabilities.

use super::{required_string, RpcError, INVALID_PARAMS};
use serde_json::{json, Map, Value};

const WORKFLOWS: &[(&str, &str, &str)] = &[
    (
        "publish_package",
        "Prepare, verify and publish an exact workspace revision.",
        "Check tools/list for the supported profile. Start with create_package or use open_workspace with package_name for a unified publication. \
         Send apply_change_set with workspace_id, expected_revision and a fresh idempotency_key. Retry only an identical request with that key. \
         In a unified workspace use put_import with library and type. Set version to the provider's version_hash for every native_package before publication. \
         Stage the caller's qualified interface, required contract and signature before sending a second change set with a call such as provider::value(). \
         Carry hashes from identities across change sets. For native libraries select shared_library_only, shared_library_first, static_library_only or static_library_first. \
         Use the same library and type in the foreign declaration and specify callingConvention. \
         Run verify_workspace at the new revision. For Linux x86-64 C exports request native_candidate with target, artifact_kind and optimize to check the selected native inputs before commit. Inspect report.ok, failures, dependency_upgrade and any recorded assumptions. \
         Resolve failed obligations before commit_workspace, which verifies again. A unified publication needs no version label. \
         Select a unified build by package_name. For exact replay repeat the same build request with the complete build_inputs object as expected_build_inputs. \
         Use expected_version_hash, expected_imports, expected_dependencies or expected_native_resolutions for individual checks.",
    ),
    (
        "upgrade_dependency",
        "Check a provider replacement against every affected caller and target.",
        "In a unified consumer, inspect the current native_package slot. Use put_import with the same library and type and the provider's exact version_hash. \
         Keep the caller's original interface and required contract. Run verify_workspace. Check changed_package_pins and dependency_upgrade.providers, checks and failures. \
         Compare the previous and candidate versions and import pins, caller_impl_hash, call_site, target and contract hashes. Fix the failing obligation or restore the original inputs. \
         Recheck implementation conformance and the selected bindings. A caller proof based only on an unchanged contract survives a compatible replacement. \
         On a tool error inspect code, message and verification in the JSON text or the llmlang/toolError metadata.",
    ),
    (
        "reuse_function",
        "Decide whether an existing implementation can satisfy a proposal.",
        "Review apply_change_set diagnostics. DuplicateFunctionBody is advisory. BodyHash compares canonical bodies. ImplHash also commits to signature, provided contract and declared scope. \
         For proven exact identity reuse the immutable implementation where visible. For not_checked compare architecture, OS and binding eligibility. \
         For incompatible keep the proposed signature and contract. Never widen a scope or substitute a candidate automatically. \
         A restricted implementation requires a binding. A cross-package reference requires the caller's own native_package import and interface requirement. \
         Verify and commit the exact revision normally. No duplicate waiver is needed.",
    ),
];

pub(super) fn list(params: &Map<String, Value>) -> Result<Value, RpcError> {
    if params.contains_key("cursor") {
        return Err(INVALID_PARAMS);
    }
    let prompts: Vec<_> = WORKFLOWS.iter().map(|(name, description, _)| {
        json!({"name": name, "description": description, "arguments": []})
    }).collect();
    Ok(json!({"prompts": prompts}))
}

pub(super) fn get(params: &Map<String, Value>) -> Result<Value, RpcError> {
    let name = required_string(params, "name")?;
    if params
        .get("arguments")
        .is_some_and(|args| !args.as_object().is_some_and(Map::is_empty))
    {
        return Err(INVALID_PARAMS);
    }
    let (_, description, guide) = WORKFLOWS
        .iter()
        .find(|(candidate, _, _)| *candidate == name)
        .ok_or(INVALID_PARAMS)?;
    let profile = if cfg!(feature = "unified-conformance") {
        "This conformance daemon accepts unified workspaces for edition 2.5.8.1.1."
    } else {
        "Unified authoring is disabled on this daemon. Unified steps require the separate conformance build."
    };
    Ok(json!({
        "description": description,
        "messages": [{"role":"user", "content":{
            "type":"text", "text":format!("{profile}\n{guide}\nRead llmlang://doc/server.md for request examples.")
        }}]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{tools, Adapter, Server, Session};

    #[test]
    fn initialized_clients_discover_the_same_argument_free_workflows() {
        let root = tempfile::tempdir().unwrap();
        let mut adapter = Adapter {
            server: Server::open(&root.path().join("state")).unwrap(),
            tools: tools(),
        };
        for version in crate::SUPPORTED_VERSIONS {
            let mut session = Session::New;
            let mut request = |method: &str, params: Value| {
                let mut rpc = json!({"jsonrpc":"2.0", "method":method, "params":params});
                if !method.starts_with("notifications/") {
                    rpc["id"] = json!(1);
                }
                adapter.request(&mut session, rpc).unwrap_or_default()
            };
            assert_eq!(request("prompts/list", json!({}))["error"]["code"], -32600);
            let hello = request("initialize", json!({"protocolVersion": version}));
            assert_eq!(hello["result"]["capabilities"]["prompts"], json!({}));
            request("notifications/initialized", json!({}));
            let listed = request("prompts/list", json!({}));
            let prompts = listed["result"]["prompts"].as_array().unwrap();
            assert_eq!(prompts.len(), WORKFLOWS.len());
            for prompt in prompts {
                let message = request(
                    "prompts/get",
                    json!({"name":prompt["name"], "arguments":{}}),
                );
                assert_eq!(message["result"]["description"], prompt["description"]);
                let content = &message["result"]["messages"][0]["content"];
                assert_eq!(content["type"], "text");
                let text = content["text"].as_str().unwrap();
                assert!(text.contains("llmlang://doc/server.md"));
                assert_eq!(
                    text.contains("2.5.8.1.1"),
                    cfg!(feature = "unified-conformance")
                );
            }
            for bad in [
                json!({"name":"absent"}),
                json!({"name":"publish_package","arguments":[]}),
                json!({"name":"reuse_function","arguments":{"unexpected":"value"}}),
            ] {
                assert_eq!(request("prompts/get", bad)["error"]["code"], -32602);
            }
            assert_eq!(
                request("prompts/list", json!({"cursor":"unknown"}))["error"]["code"],
                -32602
            );
        }
    }
}
