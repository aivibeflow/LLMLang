use super::*;
use crate::{Server, StateStore};
use serde_json::{json, Value};

const SIG: &str = "(x: I32, y: I32) -> I32";
fn add(name: &str, role: &str, body: &str) -> Vec<Value> {
    let api = format!("{role}_api");
    vec![
        json!({"op":"put_function","id":role,"signature":SIG,"canonical_body":body,"provided_contract":{"local":"plain"}}),
        json!({"op":"put_interface","id":api,"name":format!("{name}.{role}"),"signature":SIG,"public_contract":{"local":"plain"}}),
        json!({"op":"bind","interface":{"local":api},"implementation":{"local":role},"expected_implementation":null}),
    ]
}
fn stage(s: &mut Server, name: &str, mut ops: Vec<Value>) -> Result<Value> {
    let ws=s.call("create_package",json!({"name":name,"language_version":llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,"unified":true}))?;
    ops.insert(0, json!({"op":"put_contract","id":"plain","rules":[]}));
    s.call("apply_change_set",json!({"workspace_id":ws["workspace_id"],"expected_revision":0,"idempotency_key":"stage","operations":ops}))
}

#[test]
fn selected_slot_permutations_bind_both_declarations_and_edges() -> Result<()> {
    let dir = crate::tests::private_state_directory();
    let mut server = Server::open_with_store(dir.path(), StateStore::File)?;
    let provider = stage(&mut server, "pairs", add("pairs", "pick", "{ return x; }"))?;
    let scope =
        json!({"workspace_id":provider["workspace_id"],"expected_revision":provider["revision"]});
    server.call("verify_workspace", scope.clone())?;
    let pubpin = server.call("commit_workspace", scope)?;
    let mut ops = vec![
        json!({"op":"put_import","library":"pairs","type":"native_package","version":pubpin["version_hash"]}),
        add("pairs", "pick", "")[1].clone(),
    ];
    ops.extend(add("client", "second", "{ return y; }"));
    let root = stage(&mut server, "client", ops)?;
    let ids = &root["identities"];
    let mut ops = vec![json!({"op":"put_contract","id":"plain","rules":[]})];
    ops.extend(add("client", "reverse", "{ return pairs::pick(y, x); }"));
    ops.extend(add(
        "client",
        "direct",
        &format!(
            "{{ return call({}, {}, y, x); }}",
            ids["second"], ids["plain"]
        ),
    ));
    let ws=server.call("apply_change_set",json!({"workspace_id":root["workspace_id"],"expected_revision":root["revision"],"idempotency_key":"calls","operations":ops}))?;
    let p = &server.state.workspaces[ws["workspace_id"].as_str().unwrap()].program;
    let target = native::LINUX_X86_64;
    let members = publication::target_members(&server, p, target, false)?;
    // Only the package call crosses an import boundary. Its evidence must
    // follow the selected provider even though neither signature has loans.
    assert_eq!(members.links.len(), 1);
    let (site, implementation) = members.links.first_key_value().unwrap();
    assert_eq!(site.0, ws["identities"]["reverse"]);
    assert_eq!(implementation.as_str(), provider["identities"]["pick"]);
    assert_eq!(members.dependent_bindings.len(), 1);
    let binding = &members.dependent_bindings[site];
    assert_eq!(binding.interface.version_hash, pubpin["version_hash"]);
    assert_eq!(binding.interface.interface_hash, site.1.required_interface_hash);
    assert_eq!(binding.interface.required_contract_hash, site.1.required_contract_hash);
    assert_eq!((binding.target_arch.as_str(), binding.target_os.as_str()), target);
    assert!(binding.binding_arch.is_empty() && binding.binding_os.is_empty());
    assert!(binding.provider_inputs_hash.is_some());
    let deps = server.selected_providers(&members)?;
    let mut bindings = native::CallBindings {
        package_links: members.links,
        ..Default::default()
    };
    let mut package = server.validate(p)?;
    let mut out = server.native_output(p, &mut package, target)?;
    let source = out.source.clone();
    let selected = provider["identities"]["pick"].as_str().unwrap();
    let second = ids["second"].as_str().unwrap();
    let check = |out: &native::Output, bindings: &native::CallBindings| {
        check_output(&package, bindings, Some(&deps), target, out)
    };
    check(&out, &bindings)?;
    for (name, callee) in [("reverse", selected), ("direct", second)] {
        let id = ws["identities"][name].as_str().unwrap();
        let call = format!("llmlang_source_{callee} (y , x) ?");
        for (old, new) in [
            (
                format!("llmlang_source_{id} (x : I32 , y : I32)"),
                format!("llmlang_source_{id} (y : I32 , x : I32)"),
            ),
            (
                format!("fn llmlang_source_{callee} ("),
                format!("extern \"C\" fn llmlang_source_{callee} ("),
            ),
            (
                format!("llmlang_source_{callee} (x : I32 , y : I32)"),
                format!("llmlang_source_{callee} (y : I32 , x : I32)"),
            ),
            (call.clone(), call.replace("y , x", "x , y")),
            (call.clone(), call.replace("y , x", "y , y")),
            (
                call.clone(),
                call.replace(callee, if name == "reverse" { second } else { selected }),
            ),
            (call.clone(), call.replace("y , x", "y as u32 as I32 , x")),
        ] {
            out.source = source.replacen(&old, &new, 1);
            assert_ne!(out.source, source, "{old}");
            assert!(check(&out, &bindings).is_err(), "{new}");
        }
        out.source = source.clone();
        let original = out.calls[id].clone();
        let mut stale = original.first().unwrap().clone();
        stale.required_contract_hash = "f".repeat(64);
        out.calls.insert(id.into(), BTreeSet::from([stale]));
        assert!(check(&out, &bindings).is_err());
        out.calls.insert(id.into(), original);
    }
    check(&out, &bindings)?;
    *bindings.package_links.values_mut().next().unwrap() = second.into();
    assert!(check(&out, &bindings).is_err());
    Ok(())
}
