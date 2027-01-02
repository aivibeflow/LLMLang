//! Closed typed Linux launcher with the caller-owned mode-three destination.

use super::{
    bootstrap_launcher::{self, dispatch::Dispatch, LINK_BYTES, LINK_WIDTH},
    bootstrap_callable, bootstrap_source_tokens::{self, Profile}, ordinary_project_helper, ordinary_run_frame as frame, owned_linux_projection::{self, Projection}, DirectCall, PackageCall,
    AST_ENCODING_VERSION, empty_length_contract,
};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::Block;

pub const KIND: &str = "ordinary_compiler_launcher";
pub const SIGNATURE: &str = "(args: LaunchArgs) -> ExitStatus";
pub const PROTOTYPES: [&str; 8] = [
    frame::SIGNATURE,
    super::frame_validator::SIGNATURE,
    super::command_dispatch::SIGNATURE,
    super::guard_projector::DISPATCH_SIGNATURE,
    super::row_projector::SIGNATURE,
    super::prefix_rewrite::SIGNATURE,
    ordinary_project_helper::SIGNATURE,
    super::command_rewrite::LEAF_SIGNATURE,
];

/// The body stores resolved identities in prototype order. Unlike the
/// implementation pin, the interface path also distinguishes local aliases.
pub fn retained_paths(ast: &Value) -> Result<[String; 8]> {
    let sites = ast["body"]["local_calls"].as_array().ok_or_else(|| invalid("missing launcher calls"))?;
    sites.iter().map(|site| site["interface"].as_str().map(str::to_owned)
        .ok_or_else(|| invalid("missing launcher interface")))
        .collect::<Result<Vec<_>>>()?.try_into().map_err(|_| invalid("expected eight launcher paths"))
}

fn command_tail(block: &Block) -> Result<Block> {
    let mut block = block.clone();
    bootstrap_callable::take(&mut block)?;
    bootstrap_source_tokens::take(&mut block)?;
    owned_linux_projection::split(&mut block)?;
    Ok(block)
}

pub fn authored_paths(block: &Block) -> Result<[String; 8]> {
    bootstrap_launcher::local_paths(&command_tail(block)?)
}

fn local_calls(paths: &[String; 8], direct: &[DirectCall; 8]) -> Result<Value> {
    let (owner, _) = paths[0].rsplit_once('.').ok_or_else(|| invalid("missing launcher namespace"))?;
    frame::check_paths(owner, paths.each_ref().map(String::as_str))?;
    for path in paths {
        frame::slot_path(path)?;
        if path.rsplit_once('.').map(|(scope, _)| scope) != Some(owner) {
            return Err(invalid("foreign launcher provider"));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for call in direct {
        call.validate()?;
        if call.required_contract_hash != empty_length_contract() || !seen.insert(&call.impl_hash) {
            return Err(invalid("missing or ambiguous launcher direct provider"));
        }
    }
    Ok(Value::Array(direct.iter().zip(paths).map(|(call, path)|
        json!({"kind": "direct_call", "reference": call, "interface": path})).collect()))
}

pub fn namespace(ast: &Value) -> Result<&str> {
    ast["body"]["local_calls"][0]["interface"].as_str()
        .and_then(|name| name.rsplit_once('.').map(|(owner, _)| owner))
        .ok_or_else(|| invalid("missing local launcher namespace"))
}

pub fn selected_direct_calls(ast: &Value) -> Result<[DirectCall; 8]> {
    let sites = &ast["body"]["local_calls"];
    let calls = sites.as_array().ok_or_else(|| invalid("missing launcher calls"))?
        .iter().map(|site| serde_json::from_value(site["reference"].clone()))
        .collect::<std::result::Result<Vec<DirectCall>, _>>()?
        .try_into().map_err(|_| invalid("expected eight launcher calls"))?;
    if *sites != local_calls(&retained_paths(ast)?, &calls)? {
        return Err(invalid("incorrect ordinary launcher direct calls"));
    }
    Ok(calls)
}

fn body(
    paths: &[String; 8], direct: &[DirectCall; 8], markers: [String; 2],
    io: &[PackageCall; 4], owner:&Value, reading: &[String; 2], window: u64, minimum: u64, dispatch: &Dispatch, projections: &[Projection], profile: Option<&Profile>, callable: Option<&str>,
) -> Result<Value> {
    if !(super::byte_renderer_source::reserved::MAX_ADDITIONAL..=i64::MAX as u64).contains(&minimum) {
        return Err(invalid("invalid projection reservation"));
    }
    frame::check_record(owner)?;
    frame::Frame::check_ordered(io, reading)?;
    if (window == bootstrap_launcher::FLOW_COMMAND_WINDOW) != matches!(callable, Some(bootstrap_callable::FLOW_VERSION | bootstrap_callable::VECTOR_VERSION | bootstrap_callable::OWNER_VERSION | bootstrap_callable::HOSTED_VERSION | bootstrap_callable::TICKET_VERSION)) {
        return Err(invalid("flow launcher must use its checked receive window"));
    }
    if window == bootstrap_launcher::OWNED_COMMAND_WINDOW && projections.is_empty() && profile.is_none() {
        return Err(invalid("owned command window requires an owned Linux projection"));
    }
    let mut body = json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": KIND, "parameters": ["LaunchArgs"], "result": "ExitStatus",
        "stdio": io.iter().map(|call|
            json!({"kind": "package_call", "reference": call})).collect::<Vec<_>>(),
        "local_calls": local_calls(paths, direct)?,
        "ordered_argument_dispatch": dispatch.encode(),
        "receive": {"owner": frame::compact(owner), "limits": [window, 16385, 12289, 8193, 1285],
            "read": "exclusive_buffer_suffix", "eof": "shared_initialized_prefix", "interrupt": "retry"},
        "links": {"storage": LINK_BYTES, "pin_bytes": LINK_WIDTH, "input_start": 4, "view": "completed_prefix"},
        "mode_three": {"malformed": 1, "capacity_error": 2, "limit": i64::MAX,
            "minimum": minimum,
            "dynamic_lengths": ["implementation", "contract"], "result": "consume_on_zero_status"},
        "send": {"before_stdout": "nonempty_projection", "file_sinks": ["stdout", "input"], "write_error": 2}
    }});
    frame::retain_reader(&mut body, reading);
    bootstrap_launcher::check_markers(&markers)?;
    if markers != bootstrap_launcher::v1_markers() {
        body["body"]["portable_markers"] = json!(markers);
    }
    let mut forms = std::collections::BTreeSet::new();
    let mut recipes = Vec::with_capacity(projections.len());
    for projection in projections {
        if projection.frame.len() as u64 >= window {
            return Err(invalid("owned Linux row exceeds the selected receive window"));
        }
        let form = projection.form()?;
        if !forms.insert(form) {
            return Err(invalid("duplicate owned Linux projection"));
        }
        if matches!(callable, Some(bootstrap_callable::HOSTED_VERSION | bootstrap_callable::TICKET_VERSION))
            && form == owned_linux_projection::Form::Row
            && &projection.frame[projection.fields()?[0].clone()] != direct[4].impl_hash.as_bytes()
        {
            return Err(invalid("unknown hosted row projector"));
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
    Ok(matches!(callable_version(ast)?, Some(bootstrap_callable::HOSTED_VERSION | bootstrap_callable::TICKET_VERSION)))
}

pub fn callable(ast: &Value) -> Result<bool> {
    Ok(callable_version(ast)?.is_some())
}

pub fn callable_version(ast: &Value) -> Result<Option<&str>> {
    match ast["body"].get("bootstrap_callable") {
        Some(version) if *version == bootstrap_callable::VERSION => Ok(Some(bootstrap_callable::VERSION)),
        Some(version) if *version == bootstrap_callable::TYPED_VERSION => Ok(Some(bootstrap_callable::TYPED_VERSION)),
        Some(version) if *version == bootstrap_callable::FLOW_VERSION => Ok(Some(bootstrap_callable::FLOW_VERSION)),
        Some(version) if *version == bootstrap_callable::TICKET_VERSION => Ok(Some(bootstrap_callable::TICKET_VERSION)),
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

pub fn reservation_base(ast: &Value) -> Result<u64> {
    ast["body"]["mode_three"]["minimum"].as_u64()
        .ok_or_else(|| invalid("missing launcher reservation"))
}

fn retained_markers(ast: &Value) -> Result<[String; 2]> {
    match ast["body"].get("portable_markers") {
        Some(value) => Ok(serde_json::from_value(value.clone())?),
        None => Ok(bootstrap_launcher::v1_markers()),
    }
}

pub fn requirements(ast: &Value) -> Result<[PackageCall; 4]> {
    let io = [0, 1, 2, 3]
        .map(|index| serde_json::from_value(ast["body"]["stdio"][index]["reference"].clone()))
        .into_iter()
        .collect::<std::result::Result<Vec<PackageCall>, _>>()?;
    let io: [PackageCall; 4] = io
        .try_into()
        .map_err(|_| invalid("ordinary launcher requires four I/O references"))?;
    let reading = frame::Acquisition::Body(ast).reader(&io[1])?;
    let owner=frame::expanded(&ast["body"]["receive"]["owner"]);
    let markers = retained_markers(ast)?;
    if body(&retained_paths(ast)?, &selected_direct_calls(ast)?, markers, &io, &owner, &reading, receive_window(ast)?, reservation_base(ast)?, &Dispatch::retained(&ast["body"])?, &projections(ast)?, token_profile(ast)?.as_ref(), callable_version(ast)?)? != *ast {
        return Err(invalid("noncanonical ordinary launcher"));
    }
    Ok(io)
}

/// Launcher bodies retain the call keys. The corresponding nominal result
/// names live in the typed prototype and the named match arms.
fn resolve_frame(source:&Block,io:&[PackageCall;4],acquisition:frame::Acquisition<'_>)->Result<frame::Frame>{
    let (outcome,error)=frame::source_results(source).ok_or_else(||invalid("missing launcher read result types"))?;
    let frame=if matches!(acquisition,frame::Acquisition::Signatures(_)){
        let selected=frame::Frame::resolve(io.clone(),acquisition)?;
        if selected.outcome!=outcome || selected.error!=error {
            return Err(invalid("launcher read arms differ from selected signature"));
        }
        selected
    }else{
        frame::Frame {reading: acquisition.reader(&io[1])?,io:io.clone(),owner:acquisition.result(&io[0],&error)?,outcome,error}
    };
    frame.check_io()?;
    Ok(frame)
}

pub fn selected_frame(row:&Value)->Result<frame::Frame> {
    let ast=&row["canonical_body"];
    let source=row["named_text"]["text"].as_str().ok_or_else(||invalid("missing named launcher source"))?;
    let block:Block=syn::parse_str(source).map_err(|_|invalid("invalid launcher source"))?;
    let tail = command_tail(&block)?;
    if Dispatch::ordinary(&tail)? != Dispatch::retained(&ast["body"])? {
        return Err(invalid("selected launcher argument guards differ from source"));
    }
    if bootstrap_launcher::local_paths(&tail)? != retained_paths(ast)? {
        return Err(invalid("launcher local bindings differ from source"));
    }
    let io=requirements(ast)?;
    let selected = resolve_frame(&block,&io,frame::Acquisition::Body(ast))?;
    selected.check_sites(&bootstrap_launcher::source_io(&block)?)?;
    Ok(selected)
}

pub(crate) fn project(source: &str, direct: &[DirectCall; 8], io: &[PackageCall; 4], acquisition: frame::Acquisition<'_>) -> Result<(String, Value)> {
    let mut authored: Block = syn::parse_str(source).map_err(|error| invalid(error.to_string()))?;
    let selected=resolve_frame(&authored,io,acquisition)?;
    selected.check_sites(&bootstrap_launcher::source_io(&authored)?)?;
    let named = authored.to_token_stream().to_string();
    let window = bootstrap_launcher::ordinary_launch_window(&authored)?;
    let prefix = bootstrap_callable::take(&mut authored)?;
    if prefix.as_ref().and_then(|branch| branch.archived_namespace.as_ref())
        .is_some_and(|name| name != &io[0].package_slot)
    {
        return Err(invalid("archived callable namespace differs from the selected package"));
    }
    let callable = prefix.map(|branch| branch.version());
    let profile = bootstrap_source_tokens::take(&mut authored)?;
    let projections = owned_linux_projection::split(&mut authored)?;
    let paths = bootstrap_launcher::local_paths(&authored)?;
    let markers = bootstrap_launcher::portable_markers(&authored)?;
    let minimum = bootstrap_launcher::reservation_base(&authored)?;
    let dispatch = Dispatch::ordinary(&authored)?;
    if let frame::Acquisition::Body(ast) = acquisition {
        if dispatch != Dispatch::retained(&ast["body"])? || paths != retained_paths(ast)? || markers != retained_markers(ast)? || minimum != reservation_base(ast)? {
            return Err(invalid("launcher dispatch, paths, reservation or portable command markers differ from named source"));
        }
    }
    Ok((named, body(&paths, direct, markers, io, &selected.owner, &selected.reading, window, minimum, &dispatch, &projections, profile.as_ref(), callable)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_command_markers_are_source_data_not_call_references() {
        let parse = |left: &str, right: &str| {
            let [left, right] = [left, right].map(|value|
                syn::LitByteStr::new(value.as_bytes(), proc_macro2::Span::call_site()));
            bootstrap_launcher::portable_markers(&syn::parse_quote!({
                let output = if mode >= 4 {
                    let portable_leaf = mode == 9 && (&args[1][..] == #left || &args[1][..] == #right);
                };
            }))
        };
        let first = "a".repeat(64);
        let second = "b".repeat(64);
        let markers = parse(&first, &second).unwrap();
        assert_eq!(markers, [first.clone(), second.clone()]);
        assert!(parse(&first, &first).is_err());
        assert!(parse(&first, &"z".repeat(64)).is_err());
        let direct = std::array::from_fn(|index| DirectCall {
            impl_hash: format!("{:064x}", index + 1),
            required_contract_hash: empty_length_contract().into(),
        });
        let io = ["io.stdin", "io.read", "io.stdout", "io.write_all"].map(|role| {
            let name = format!("streams.{role}");
            let contract = if role == "io.read" {
                crate::canonical_ast::bootstrap_stdio_forward::read_prefix()
            } else {
                empty_length_contract()
            };
            let signature = "c".repeat(64);
            PackageCall {
                package_slot: "streams".into(),
                required_interface_hash: crate::semantic_identity::interface_hash(&name, contract, &signature).unwrap(),
                qualified_interface: name,
                required_contract_hash: contract.into(),
                function_signature_hash: signature,
            }
        });
        let owner = json!({"struct_impl_hash": "d".repeat(64)});
        let build = |data| body(&std::array::from_fn(|i| format!("driver.member{i}")), &direct, data, &io, &owner, &["file".into(), "dst".into()],
            bootstrap_launcher::COMMAND_WINDOW, super::super::byte_renderer_source::reserved::MAX_ADDITIONAL + 7, &Dispatch::v1(), &[], None, None).unwrap();
        let mut v1 = build(bootstrap_launcher::v1_markers());
        assert!(v1["body"].get("portable_markers").is_none());
        assert_eq!(requirements(&v1).unwrap(), io);
        v1["body"]["portable_markers"] = json!(bootstrap_launcher::v1_markers());
        assert!(requirements(&v1).is_err());
        let mut current = build(markers.clone());
        assert_eq!(retained_markers(&current).unwrap(), markers);
        assert_eq!(requirements(&current).unwrap(), io);
        assert_eq!(selected_direct_calls(&current).unwrap(), direct);
        current["body"]["portable_markers"][1] = json!(first);
        assert!(requirements(&current).is_err());
    }

    #[test]
    fn launcher_paths_and_references_share_one_local_namespace() {
        let direct = std::array::from_fn(|index| DirectCall {
            impl_hash: format!("{:064x}", index + 1),
            required_contract_hash: empty_length_contract().into(),
        });
        let mut ast = json!({"body": {"local_calls": local_calls(&std::array::from_fn(|i| format!("other.driver.operand{i}")), &direct).unwrap()}});
        assert_eq!(namespace(&ast).unwrap(), "other.driver");
        assert_eq!(selected_direct_calls(&ast).unwrap(), direct);
        for (index, role) in retained_paths(&ast).unwrap().into_iter().enumerate() {
            let mut forged = ast.clone();
            forged["body"]["local_calls"][index]["interface"] = json!(format!("foreign.{role}"));
            assert!(selected_direct_calls(&forged).is_err());
        }
        ast["body"]["local_calls"][3]["reference"] = json!(direct[2]);
        assert!(selected_direct_calls(&ast).is_err());
    }

    #[test]
    fn local_frame_consumers_must_agree() {
        let good = syn::parse_quote!({
            match ports::validator() {}
            match other::tool::produce(frame, false, arity, dst) {}
            return other::tool::start() as I32;
        });
        assert_eq!(frame::source_owner(&good).unwrap(), "other.tool");
        let mixed = syn::parse_quote!({
            match foreign::produce(frame, false, arity, dst) {}
            return other::tool::start() as I32;
        });
        assert!(frame::source_owner(&mixed).is_err());
    }
}

#[test]
fn ordinary_launcher_replays_authored_transfers_and_rejects_stale_bindings() -> Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/bootstrap_rust_compiller");
    let package = crate::load(&root, crate::SUPPORTED_LANGUAGE_VERSIONS, Default::default())?;
    let row = package.tables["functions"].values()
        .find(|row| row["canonical_body"]["body"]["kind"] == KIND).unwrap();
    let ast = &row["canonical_body"];
    let direct = selected_direct_calls(ast)?;
    let original = requirements(ast)?;
    let mut io = original.clone();
    // Renaming a call must leave archived rows inside byte literals intact.
    use syn::visit_mut::{self, VisitMut};
    struct Rename<'a> {
        old: &'a str,
        new: syn::Path,
        count: usize,
    }
    impl VisitMut for Rename<'_> {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if let syn::Expr::Path(path) = call.func.as_mut() {
                if super::package_call::qualified_path(path).as_deref() == Some(self.old) {
                    path.path = self.new.clone();
                    self.count += 1;
                }
            }
            visit_mut::visit_expr_call_mut(self, call);
        }
    }
    let text = row["named_text"]["text"].as_str().unwrap();
    // Same spelling at disjoint argument counts is unambiguous. Changing a
    // selector must alter the semantic body and invalidate the old association.
    let revised = text.replacen(r#"b"project-guard""#, r#"b"emit-packet""#, 1)
        .replacen(r#"b"project-frame""#, r#"b"emit-packet""#, 1).replacen(r#"b"project-call""#, r#"b"project-execute""#, 1);
    let mut expected = ast.clone();
    expected["body"]["ordered_argument_dispatch"] = json!({"selectors_by_mode": [
        "project-execute", "emit-packet", "project-helper", "emit-packet", "project-span-helper",
        "project-validator", "project-emitter", "project-launch", "project-projector",
        "project-validator-projector", "project-launcher-projector"
    ]});
    assert!(project(&revised, &direct, &original, frame::Acquisition::Body(ast)).is_err());
    let (_, decoded) = project(&revised, &direct, &original, frame::Acquisition::Body(&expected))?;
    assert_eq!(decoded, expected);
    let mut selected = json!({"canonical_body": decoded, "named_text": {"text": revised}});
    let frame = selected_frame(&selected)?;
    assert_eq!(frame.io, original);
    let mut changed = original.clone();
    let mut rows = package.tables["function_signatures"].clone();
    changed[1] = frame::test_requirement(
        &mut rows, &original[1].package_slot,
        original[1].qualified_interface.strip_prefix(&format!("{}.", original[1].package_slot)).unwrap(),
        &crate::semantic_identity::ensures_contract("read_writes_prefix(window)"),
        super::bootstrap_stdio_forward::Operation::Read.bound_prototype(
            &frame.owner, None, Some(&frame.outcome), Some(&frame.error), ["port", "window"],
        )?,
    )?;
    let (named, retained) = project(text, &direct, &changed, frame::Acquisition::Signatures(&rows))?;
    assert_eq!(retained["body"]["read_formals"], json!(["port", "window"]));
    let mut reopened = json!({"canonical_body": retained, "named_text": {"text": named}});
    assert_eq!(selected_frame(&reopened)?.io, changed);
    reopened["canonical_body"]["body"]["read_formals"][0] = json!("old_port");
    assert!(selected_frame(&reopened).is_err());
    selected["named_text"]["text"] = json!(text);
    assert!(selected_frame(&selected).is_err());
    assert_eq!(requirements(&decoded)?, original);
    assert_ne!(super::encode_body(&decoded)?, super::encode_body(ast)?);
    let mut bad = expected.clone();
    bad["body"]["ordered_argument_dispatch"]["selectors_by_mode"][2] = json!("emit-packet");
    assert!(requirements(&bad).is_err());
    for (from, to) in [
        ("project-helper", "emit-packet"),
        ("project-execute", "package-directory"),
        ("project-emitter", "inspect-linux-bootstrap-tokens"),
        ("project-helper", "--check-package"),
        ("4 if & args [0] [..] ==", "3 if & args [0] [..] =="),
        ("4 if & args [0] [..] ==", "4 if & args [1] [..] =="),
        ("4 if & args [0] [..] ==", "4 if & args [0] [..] !="),
    ] {
        let changed = revised.replacen(from, to, 1);
        assert_ne!(changed, revised, "unexercised guard {from}");
        assert!(bootstrap_launcher::ordinary_launch_window(&syn::parse_str(&changed).unwrap()).is_err());
    }
    let mut block: Block = syn::parse_str(text).unwrap();
    for (index, role) in [(0, "run_frame"), (1, "channel.validator"), (2, "render_reserved"), (3, "flush")] {
        let call = &mut io[index];
        let name = format!("{}.{role}", call.package_slot);
        let mut rename = Rename {
            old: &call.qualified_interface, new: frame::slot_path(&name)?, count: 0,
        };
        rename.visit_block_mut(&mut block);
        assert!(rename.count >= if index >= 2 { 2 } else { 1 });
        call.qualified_interface = name;
        call.required_interface_hash = crate::semantic_identity::interface_hash(
            &call.qualified_interface, &call.required_contract_hash, &call.function_signature_hash,
        )?;
    }
    let source = block.to_token_stream().to_string();
    let project_source = |calls: &[PackageCall; 4]| project(&source, &direct, calls, frame::Acquisition::Body(ast));
    let (named, body) = project_source(&io)?;
    assert_eq!(requirements(&body)?, io);
    let reopened = json!({"canonical_body": body, "named_text": {"text": named}});
    assert_eq!(selected_frame(&reopened)?.io, io);
    assert!(project_source(&original).is_err());
    let mut updated = ast.clone();
    let owner = namespace(ast)?;
    for (index, old) in retained_paths(ast)?.iter().enumerate() {
        let name = format!("{owner}.renamed{index}");
        let mut rename = Rename { old, new: frame::slot_path(&name)?, count: 0 };
        rename.visit_block_mut(&mut block);
        assert_eq!(rename.count, if index == 4 { 2 } else { 1 });
        updated["body"]["local_calls"][index]["interface"] = json!(name);
    }
    let renamed = block.to_token_stream().to_string();
    assert!(project(&renamed, &direct, &io, frame::Acquisition::Body(ast)).is_err());
    let (_, rebound) = project(&renamed, &direct, &io, frame::Acquisition::Body(&updated))?;
    assert_eq!(retained_paths(&rebound)?, retained_paths(&updated)?);
    let mixed = renamed.replacen("renamed4", "different", 1);
    assert!(project(&mixed, &direct, &io, frame::Acquisition::Body(&updated)).is_err());
    io[1].required_interface_hash = original[1].required_interface_hash.clone();
    assert!(project_source(&io).is_err());
    Ok(())
}
