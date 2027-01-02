use super::*;
use crate::{
    constant,
    structure::{CopyPolicy, Variant},
    Package,
};

fn units(package: &mut Package, name: &str, variants: &[&str]) -> Result<String> {
    package.stage_constant(
        name,
        &constant::Declaration::Enum {
            copy_policy: CopyPolicy::Copyable,
            variants: variants
                .iter()
                .map(|name| Variant {
                    name: (*name).into(),
                    payload: vec![],
                })
                .collect(),
        },
    )
}

#[test]
fn darwin_stream_checks_local_roles_and_provider_calls() -> Result<()> {
    let manifest = super::super::file_acquisition::manifest();
    let mut package = Package::empty(manifest.clone()).as_unified_profile()?;
    let access = units(
        &mut package,
        "channels.Rights",
        &["ReadOnly", "WriteOnly", "ReadWrite"],
    )?;
    let error = units(
        &mut package,
        "channels.Failure",
        &[
            "InvalidInput",
            "InvalidAccess",
            "NotFound",
            "AlreadyExists",
            "PermissionDenied",
            "NotRegularFile",
            "Interrupted",
            "UnexpectedEof",
            "WriteZero",
            "StorageFull",
            "Unsupported",
            "Other",
        ],
    )?;
    let owner = package.stage_structure(&serde_json::from_value(json!({
        "name":"channels.Port", "parents":[], "copy_policy":"forbidden",
        "fields":[{"name":"handle","type":"I32"},{"name":"access","type":{"constant_hash":access}}],
        "cleanup":"release","resource":{"field":"handle","profile":"darwin_file_descriptor"}
    }))?)?;
    let signature = crate::parse_function_signature(
        &manifest,
        &format!(
            "safe () -> {}",
            json!({"result":[{"struct_impl_hash":owner},{"constant_hash":error}]})
        ),
    )?;
    let source = Stream::Stderr
        .source_block(&parse_quote!(ports::system), &owner, &access, &error)
        .to_token_stream()
        .to_string();
    let layouts = BTreeMap::new();
    let profile = TargetAbiProfile::for_native_target(("aarch64", "macos"))?;
    let checked = project("channels", &package, &signature, &source, &layouts, &profile)?.unwrap();
    assert_eq!(checked.provider.as_deref(), Some("ports.system"));
    assert_eq!(checked.operation, Operation::Stderr);
    assert_eq!(checked.records, [owner]);
    assert_eq!(checked.named, source);
    for changed in [
        source.replacen("ports", "unreviewed", 1),
        source.replace("67i32", "68i32"),
        source.replace(&access, &error),
        source.replace("WriteOnly", "ReadOnly"),
    ] {
        assert_ne!(changed, source);
        assert!(project("channels", &package, &signature, &changed, &layouts, &profile).is_err());
    }
    assert!(project("elsewhere", &package, &signature, &source, &layouts, &profile).is_err());
    Ok(())
}

#[test]
fn darwin_transfer_checks_the_local_operand_contract_and_borrow() -> Result<()> {
    let manifest = super::super::file_acquisition::manifest();
    let mut package = Package::empty(manifest.clone()).as_unified_profile()?;
    let layouts = &BTreeMap::new();
    let profile = &TargetAbiProfile::for_native_target(("aarch64", "macos"))?;
    let file = "ab".repeat(32);
    let outcome = "cd".repeat(32);
    let error = "ef".repeat(32);
    let receiver = json!({"borrow":"exclusive","type":{"struct_impl_hash":file}});
    let original = super::super::file_transfer::read_prefix();
    let renamed = crate::semantic_identity::ensures_contract("read_writes_prefix(payload)");
    for (member, operand, prefix, valid) in [
        ("ports.flush", "dst", None, true),
        ("ports::nested.receive", "dst", Some(original), true),
        ("ports.take", "payload", Some(renamed.as_str()), true),
        ("ports.stale", "payload", Some(original), false),
    ] {
        let read = prefix.is_some();
        let result = if read { json!({"constant_hash":outcome}) } else { json!("U64") };
        let buffer = if read { "&mut [U8]" } else { "&[U8]" };
        let contract = prefix.unwrap_or(super::super::file_open_active::open_contract());
        let signature = json!({"safety":"safe","parameters":[{"name":"file","type":receiver},
            {"name":operand,"type":buffer}],"result":{"result":[result,{"constant_hash":error}]}});
        let pin = package.stage_function_signature(&signature)?;
        let key = crate::semantic_identity::interface_hash(member, contract, &pin)?;
        package.tables.get_mut("interfaces").unwrap().insert(key.clone(), json!({
            "name":member, "interface_hash":key, "public_contract_hash":contract,
            "function_signature_hash":pin,
        }));
        let path = super::super::ordinary_run_frame::slot_path(member)?;
        let block: Block = parse_quote!({
            let n = 0; let limit = 1;
            while n < limit { match #path(file, dst) { _ => break } }
            Ok(())
        });
        let expected = read.then_some(outcome.as_str());
        let types = Types { package: &package, layouts, profile, owner: "ports" };
        let site = transfer_site(&types, &block, &file, expected, &error);
        if !valid {
            assert!(site.is_err());
            continue;
        }
        assert_eq!(site?.1, key);
        assert!(transfer_site(&types, &block, &file, (!read).then_some(outcome.as_str()), &error).is_err());
        assert!(transfer_site(&types, &block, &file, expected, &outcome).is_err());
        let other = Types { package: &package, layouts, profile, owner: "other" };
        assert!(transfer_site(&other, &block, &file, expected, &error).is_err());
        let alias = member.replace("::", ".");
        if alias != member {
            let duplicate = crate::semantic_identity::interface_hash(&alias, contract, &pin)?;
            assert_ne!(duplicate, key);
            let mut extra = package.tables["interfaces"][&key].clone();
            extra["name"] = json!(alias);
            extra["interface_hash"] = json!(duplicate);
            package.tables.get_mut("interfaces").unwrap().insert(duplicate.clone(), extra);
            let types = Types { package: &package, layouts, profile, owner: "ports" };
            assert!(matches!(transfer_site(&types, &block, &file, expected, &error),
                Err(problem) if problem.to_string().contains("ambiguous local interface")));
            package.tables.get_mut("interfaces").unwrap().remove(&duplicate);
        }
        package.tables.get_mut("interfaces").unwrap().get_mut(&key).unwrap()["public_contract_hash"] = json!(file);
        let types = Types { package: &package, layouts, profile, owner: "ports" };
        assert!(transfer_site(&types, &block, &file, expected, &error).is_err());
    }
    Ok(())
}
