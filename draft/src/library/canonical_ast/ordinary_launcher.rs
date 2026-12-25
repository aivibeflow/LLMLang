//! Closed typed Linux launcher with the caller-owned mode-three destination.

use super::{
    bootstrap_launcher::{self, COMMAND_INTERFACES, LINK_BYTES, LINK_WIDTH},
    bootstrap_callable, bootstrap_source_tokens::{self, Profile}, ordinary_project_helper, ordinary_run_frame as frame, owned_linux_projection::{self, Projection}, DirectCall, PackageCall,
    AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT,
};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::Block;

pub const KIND: &str = "ordinary_compiler_launcher";
pub const SIGNATURE: &str = "(args: LaunchArgs) -> ExitStatus";
pub const NAME: &str = "bootstrap_rust_compiller.main";
pub const FRAME_NAME: &str = "bootstrap_rust_compiller.run_frame";
pub const FRAME_PIN: &str = "4ab921faa91f8dabbe591f36588318301fdde165505218b2084b84de51354bec";
pub const HELPER_PIN: &str = "dc5adbe5747c0d127b2331a7c8b556b6f3615fba38b58743a9f1932070277d88";
pub const PROJECTORS: [&str; 6] = [
    "751d5c2e563021d635ce056751537a8ae2e5561a8f46fa8a1a62982809fc2ea2",
    "af212f56789c72f6e8c65621d0b55ede1725badee6d8de46361f5841ab86b1e7",
    "0f6fef16013b0935e6f0cd3e4f325a41957f0f8c88e83fcc2d909f5376172996",
    "53603c8b3b5586b354dfd49bed9b9080e03f4d3daff7bbdaa3c42390abaf8a1d",
    HELPER_PIN,
    "463cd47a290b3f657aa697aee265e5895444e0c08e374afdc8bf074c36e9843f",
];

pub const SITES: [(&str, &str); 8] = [
    (FRAME_NAME, FRAME_PIN),
    (frame::DISPATCH[0].0, frame::DISPATCH[0].2),
    (COMMAND_INTERFACES[0], PROJECTORS[0]),
    (COMMAND_INTERFACES[1], PROJECTORS[1]),
    (COMMAND_INTERFACES[2], PROJECTORS[2]),
    (COMMAND_INTERFACES[3], PROJECTORS[3]),
    (COMMAND_INTERFACES[4], HELPER_PIN),
    (COMMAND_INTERFACES[5], PROJECTORS[5]),
];

/// These three subjects embed or transitively call the new publication-pair
/// guards. They must move together, including in the named wire record.
pub const OPEN_FRAME: &str = "4296a69dc0c13a45dd76d10b4af223a6fe37f1f699b86d57bfa832ee35920867";
pub const OPEN_PROJECTORS: [&str; 3] = [
    "7310bf498ca3c3220e4cfceb4887d46d3cb95d862882ee43ba807fbe04a3de80",
    "eea2a76ee385419bdaee9b5cf323bb28d4f7f1905cf3308d14e5c98b5d0f982e",
    "5d727dccac8afe3e18d159ba970215031d362f477dc8fa7a0e15b31b2eecec50",
];

pub fn sites(open: bool) -> [(&'static str, &'static str); 8] {
    let mut sites = SITES;
    if open {
        sites[0].1 = OPEN_FRAME;
        for (site, pin) in sites[2..5].iter_mut().zip(OPEN_PROJECTORS) {
            site.1 = pin;
        }
    }
    sites
}

pub fn uses_open_catalog(ast: &Value) -> bool {
    ast["body"]["local_calls"][2]["reference"]["impl_hash"] == OPEN_PROJECTORS[0]
}

pub fn direct_calls(open: bool) -> [DirectCall; 8] {
    sites(open).map(|(_, pin)| DirectCall {
        impl_hash: pin.into(),
        required_contract_hash: BOOTSTRAP_LENGTH_CONTRACT.into(),
    })
}

pub fn body(
    open: bool,
    io: &[PackageCall; 4], window: u64, projections: &[Projection], profile: Option<&Profile>, callable: Option<&str>,
) -> Result<Value> {
    frame::Frame { open, io: io.clone() }.canonical_body()?;
    if (window == bootstrap_launcher::FLOW_COMMAND_WINDOW) != matches!(callable, Some(bootstrap_callable::FLOW_VERSION | bootstrap_callable::VECTOR_VERSION | bootstrap_callable::OWNER_VERSION | bootstrap_callable::HOSTED_VERSION)) {
        return Err(invalid("flow launcher must use its checked receive window"));
    }
    if window == bootstrap_launcher::OWNED_COMMAND_WINDOW && projections.is_empty() && profile.is_none() {
        return Err(invalid("owned command window requires an owned Linux projection"));
    }
    let mut body = json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": KIND, "parameters": ["LaunchArgs"], "result": "ExitStatus",
        "stdio": io.iter().zip(frame::IO_IMPLEMENTATIONS).map(|(call, pin)|
            json!({"kind": "package_call", "reference": call, "implementation": pin})).collect::<Vec<_>>(),
        "local_calls": direct_calls(open).iter().zip(sites(open)).map(|(call, (name, _))|
            json!({"kind": "direct_call", "reference": call, "interface": name})).collect::<Vec<_>>(),
        "ordered_argument_dispatch": "stock_linux_command_guards",
        "receive": {"owner": frame::FILE, "limits": [window, 16385, 12289, 8193, 1285],
            "read": "exclusive_buffer_suffix", "eof": "shared_initialized_prefix", "interrupt": "retry"},
        "links": {"storage": LINK_BYTES, "pin_bytes": LINK_WIDTH, "input_start": 4, "view": "completed_prefix"},
        "mode_three": {"malformed": 1, "capacity_error": 2, "limit": i64::MAX,
            "minimum": super::byte_renderer_source::reserved::MAX_ADDITIONAL + ordinary_project_helper::FIXED_BYTES,
            "dynamic_lengths": ["implementation", "contract"], "result": "consume_on_zero_status"},
        "send": {"before_stdout": "nonempty_projection", "file_sinks": ["stdout", "input"], "write_error": 2}
    }});
    let mut interfaces = std::collections::BTreeSet::new();
    let mut recipes = Vec::with_capacity(projections.len());
    for projection in projections {
        if projection.frame.len() as u64 >= window {
            return Err(invalid("owned Linux row exceeds the selected receive window"));
        }
        if !interfaces.insert(projection.interface()?) {
            return Err(invalid("duplicate owned Linux projection"));
        }
        recipes.push(projection.canonical_body()?);
    }
    if !recipes.is_empty() {
        body["body"]["owned_linux_projections"] = Value::Array(recipes);
    }
    if let Some(profile) = profile {
        profile.links()?;
        body["body"]["bootstrap_source_token_profile"] = json!({
            "version": bootstrap_source_tokens::VERSION, "providers": profile,
        });
    }
    if let Some(version) = callable {
        if profile.is_none() {
            return Err(invalid("bootstrap callable lowering requires checked package admission"));
        }
        body["body"]["bootstrap_callable"] = json!(version);
    }
    Ok(body)
}

pub fn uses_hosted_abi(ast: &Value) -> Result<bool> {
    Ok(callable_version(ast)? == Some(bootstrap_callable::HOSTED_VERSION))
}

pub fn callable(ast: &Value) -> Result<bool> {
    Ok(callable_version(ast)?.is_some())
}

pub fn callable_version(ast: &Value) -> Result<Option<&str>> {
    match ast["body"].get("bootstrap_callable") {
        Some(version) if *version == bootstrap_callable::VERSION => Ok(Some(bootstrap_callable::VERSION)),
        Some(version) if *version == bootstrap_callable::TYPED_VERSION => Ok(Some(bootstrap_callable::TYPED_VERSION)),
        Some(version) if *version == bootstrap_callable::FLOW_VERSION => Ok(Some(bootstrap_callable::FLOW_VERSION)),
        Some(version) if *version == bootstrap_callable::HOSTED_VERSION => Ok(Some(bootstrap_callable::HOSTED_VERSION)),
        Some(version) if *version == bootstrap_callable::OWNER_VERSION => Ok(Some(bootstrap_callable::OWNER_VERSION)),
        Some(version) if *version == bootstrap_callable::VECTOR_VERSION => Ok(Some(bootstrap_callable::VECTOR_VERSION)),
        Some(_) => Err(invalid("unsupported bootstrap callable lowering profile")),
        None => Ok(None),
    }
}

pub fn token_profile(ast: &Value) -> Result<Option<Profile>> {
    ast["body"].get("bootstrap_source_token_profile").map(|value| {
        if value["version"] != bootstrap_source_tokens::VERSION {
            return Err(invalid("unsupported bootstrap source-token profile"));
        }
        serde_json::from_value(value["providers"].clone()).map_err(Into::into)
    }).transpose()
}

pub fn projections(ast: &Value) -> Result<Vec<Projection>> {
    let Some(value) = ast["body"].get("owned_linux_projections") else {
        return Ok(Vec::new());
    };
    let entries = value.as_array().ok_or_else(|| invalid("invalid owned Linux projection list"))?;
    entries.iter().map(|entry| {
        serde_json::from_value(entry["projection"].clone()).map_err(Into::into)
    }).collect()
}

pub fn receive_window(ast: &Value) -> Result<u64> {
    match ast["body"]["receive"]["limits"][0].as_u64() {
        Some(window @ (bootstrap_launcher::COMMAND_WINDOW | bootstrap_launcher::LARGE_COMMAND_WINDOW |
            bootstrap_launcher::OWNED_COMMAND_WINDOW | bootstrap_launcher::FLOW_COMMAND_WINDOW)) => Ok(window),
        _ => Err(invalid("noncanonical ordinary launcher receive window")),
    }
}

pub fn requirements(ast: &Value) -> Result<[PackageCall; 4]> {
    let io = [0, 1, 2, 3]
        .map(|index| serde_json::from_value(ast["body"]["stdio"][index]["reference"].clone()))
        .into_iter()
        .collect::<std::result::Result<Vec<PackageCall>, _>>()?;
    let io = io
        .try_into()
        .map_err(|_| invalid("ordinary launcher requires four I/O references"))?;
    if body(uses_open_catalog(ast), &io, receive_window(ast)?, &projections(ast)?, token_profile(ast)?.as_ref(), callable_version(ast)?)? != *ast {
        return Err(invalid("noncanonical ordinary launcher"));
    }
    Ok(io)
}

pub(crate) fn project(source: &str, io: &[PackageCall; 4], open: bool) -> Result<(String, Value)> {
    let mut authored: Block = syn::parse_str(source).map_err(|error| invalid(error.to_string()))?;
    let named = authored.to_token_stream().to_string();
    let window = bootstrap_launcher::ordinary_launch_window(&authored)?;
    let callable = bootstrap_callable::take(&mut authored)?.map(|branch| branch.version());
    let profile = bootstrap_source_tokens::take(&mut authored)?;
    let projections = owned_linux_projection::split(&mut authored)?;
    Ok((named, body(open, io, window, &projections, profile.as_ref(), callable)?))
}

#[test]
fn ordinary_launcher_rejects_mixed_catalogs() {
    let io = frame::IO.map(|name| PackageCall {
        package_slot: "stdlib".into(),
        qualified_interface: name.into(),
        required_interface_hash: "1".repeat(64),
        required_contract_hash: "2".repeat(64),
        function_signature_hash: "3".repeat(64),
    });
    for open in [true, false] {
        let launcher = body(open, &io, bootstrap_launcher::COMMAND_WINDOW, &[], None, None).unwrap();
        assert_eq!(requirements(&launcher).unwrap(), io);
        for index in [0, 2, 3, 4] {
            let mut mixed = launcher.clone();
            mixed["body"]["local_calls"][index]["reference"] = json!(direct_calls(!open)[index]);
            assert!(requirements(&mixed).is_err());
        }
        let frame = frame::Frame { open, io: io.clone() };
        let mut mixed = frame.canonical_body().unwrap();
        assert_eq!(frame::Frame::from_body(&mixed).unwrap().open, open);
        mixed["body"]["stdlib"]["provider_inputs_hash"] = json!(frame::provider(!open).1);
        assert!(frame::Frame::from_body(&mixed).is_err());
    }
}
