//! Check the exact ordinary frame record and its linked Rust and File sinks.

use super::{frame_source_report, replay_io, window_proof};
use crate::{
    frame_validator::ordinary_output::CheckedOutput,
    hash, native,
    obligations::{ResolvedBinding, ResolvedCall},
    validation, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        byte_renderer_source::reserved::MAX_ADDITIONAL, ordinary_run_frame as frame,
        empty_length_contract,
    },
    named_function_text::NamedFunctionText,
};
use quote::ToTokens;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use syn::{parse_quote, Block, Item, ItemFn, LitInt};

#[path = "ordinary_frame_inverse.rs"]
pub(super) mod inverse;

pub(crate) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == frame::KIND
}

pub(crate) fn reference_ir(row: &Value) -> Result<Value> {
    let frame = frame::Frame::from_body(&row["canonical_body"]).map_err(validation)?;
    let mut edges = frame
        .io
        .iter()
        .map(|call| json!({"package_call": call}))
        .collect::<Vec<_>>();
    edges.extend(frame::dispatch(&row["canonical_body"]).map_err(validation)?.map(|call| json!({
        "callee_impl_hash": call.impl_hash, "required_contract_hash": call.required_contract_hash,
    })));
    Ok(json!(edges))
}

/// Reused for the stored call rows and the selected native closure.
pub(crate) fn selected_calls(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<[ResolvedCall; 6]> {
    if target != native::LINUX_X86_64 || row["provided_contract_hash"] != empty_length_contract()
    {
        return Err(validation(
            "ordinary frame requires its exact Linux contract",
        ));
    }
    let id = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing ordinary frame identity"))?;
    let frame = frame::Frame::from_body(&row["canonical_body"]).map_err(validation)?;
    let catalog = bindings
        .interfaces
        .get(id)
        .ok_or_else(|| validation("missing ordinary frame catalog"))?;
    let mut calls = selected_io(package,id,&frame,bindings,target)?.to_vec();
    calls.extend(selected_dispatch(package, row, catalog, target)?);
    calls.try_into().map_err(|_| validation("ordinary frame requires six exact calls"))
}

pub(super) fn selected_io(
    package: &Package, id: &str, frame: &frame::Frame, bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<[ResolvedCall; 4]> {
    let io=&frame.io;
    let mut catalog = frame::Catalog::selected(&package.tables["imports"],&io[0].package_slot).map_err(validation)?;
    let mut calls = Vec::new();
    for requirement in io {
        let key = (id.into(), requirement.clone());
        let pin = bindings
            .package_links
            .get(&key)
            .ok_or_else(|| validation("missing ordinary frame I/O selection"))?;
        let binding = bindings
            .dependent_bindings
            .get(&key)
            .ok_or_else(|| validation("missing ordinary frame I/O binding evidence"))?;
        let callee = package.tables["functions"]
            .get(pin)
            .ok_or_else(|| validation("missing selected ordinary frame I/O row"))?;
        catalog.require(&binding.interface.version_hash, binding.provider_inputs_hash.as_deref())
            .map_err(validation)?;
        frame.check_provider(package, requirement, callee).map_err(validation)?;
        if callee["impl_hash"] != pin.as_str()
            || binding.interface.interface_hash != requirement.required_interface_hash
            || binding.interface.required_contract_hash != requirement.required_contract_hash
            || binding.interface.name != requirement.qualified_interface
            || callee["provided_contract_hash"] != requirement.required_contract_hash
            || (binding.target_arch.as_str(), binding.target_os.as_str()) != target
        {
            return Err(validation(
                "ordinary frame selected different I/O requirement",
            ));
        }
        calls.push(ResolvedCall {
            callee_impl_hash: pin.clone(),
            required_contract_hash: requirement.required_contract_hash.clone(),
            binding: Some(binding.clone()),
        });
    }
    calls.try_into().map_err(|_| validation("ordinary compiler requires four exact File calls"))
}

pub(super) fn selected_dispatch(
    package: &Package, row: &Value, catalog: &native::Catalog, target: native::Target<'_>,
) -> Result<[ResolvedCall; 2]> {
    let source = row["named_text"]["text"].as_str().ok_or_else(|| validation("missing dispatch source"))?;
    let body = syn::parse_str(source).map_err(validation)?;
    let owner = frame::source_owner(&body).map_err(validation)?;
    let names = frame::dispatch_paths(&body).map_err(validation)?;
    super::check_dispatch_owner(package, &owner, row)?;
    let calls = frame::dispatch(&row["canonical_body"]).map_err(validation)?;
    let select = |index: usize| {
        let name = names[index].clone();
        let (interface, _) = crate::changes::local_interface(package, &name)?
            .ok_or_else(|| validation("missing exact local dispatch interface"))?;
        let implementation = calls[index].impl_hash.as_str();
        let local = catalog
            .get(&name)
            .ok_or_else(|| validation("ordinary frame lacks its exact dispatch binding"))?;
        let (scope, pin) = local.select(target, &package.tables["functions"])?;
        if scope != target
            || pin != implementation
            || local.pin.name != name
            || local.pin.interface_hash != *interface
            || local.pin.required_contract_hash != empty_length_contract()
            || package.tables["functions"][pin]["provided_contract_hash"]
                != empty_length_contract()
        {
            return Err(validation(
                "ordinary frame changed a pinned local dispatch binding",
            ));
        }
        Ok(ResolvedCall {
            callee_impl_hash: pin.into(),
            required_contract_hash: empty_length_contract().into(),
            binding: Some(ResolvedBinding {
                target_arch: target.0.into(),
                target_os: target.1.into(),
                binding_arch: scope.0.into(),
                binding_os: scope.1.into(),
                interface: local.pin.clone(),
                provider_inputs_hash: None,
            }),
        })
    };
    Ok([select(0)?, select(1)?])
}

pub(crate) fn lower(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<(Block, BTreeSet<ResolvedCall>)> {
    let calls = selected_calls(package, row, bindings, target)?;
    let id = row["impl_hash"].as_str().expect("checked frame hash");
    let catalog = &bindings.interfaces[id];
    if ![
        "slice::len",
        "allocation::try_values",
        "allocation::into_values",
    ]
    .into_iter()
    .all(|name| {
        native::collection_operation_is_intrinsic(name, &package.manifest.language_version, catalog)
    }) {
        return Err(validation(
            "ordinary frame requires its unshadowed collection intrinsics",
        ));
    }
    let [stdin, read, stdout, write, validate, render] = calls
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    let frame=frame::Frame::from_body(&row["canonical_body"]).map_err(validation)?;
    let bytes_outcome = crate::native_constant::symbol(&frame.outcome);
    let io_error = crate::native_constant::symbol(&frame.error);
    let literal = |n: u64| LitInt::new(&n.to_string(), proc_macro2::Span::call_site());
    let [capacity, single, paired] = [
        literal(frame::CAPACITY as u64),
        literal(MAX_ADDITIONAL),
        literal(MAX_ADDITIONAL * 2),
    ];
    let body = parse_quote!({
        let mut input = match #stdin()? { Ok(file) => file, Err(_) => return Ok(2), };
        let mut buffer = [0_u8; #capacity];
        let limit: usize = #capacity;
        let mut used: usize = 0;
        loop {
            match #read(&mut input, &mut buffer[used..limit])? {
                Ok(#bytes_outcome::Bytes(count)) => { used += count as usize; if used == limit { return Ok(1); } }
                Ok(#bytes_outcome::Eof) => break,
                Err(#io_error::Interrupted) => continue,
                _ => return Ok(2),
            }
        }
        let bytes = &buffer[..used];
        let no_callee = 255_u8;
        let output = if used >= 3 && bytes[0] == b'L' && bytes[1] == b'S' && bytes[2] == b'C' {
            if used < 5 { return Ok(1); }
            let split = 5 + (bytes[3] as usize) * 256 + (bytes[4] as usize);
            if split < 14 || split > used || used - split < 9 { return Ok(1); }
            let helper_body = &bytes[5..split];
            let caller_body = &bytes[split..];
            if helper_body[2] != b'W' || caller_body[2] != b'W' { return Ok(1); }
            let callee_arity = helper_body[3];
            if !#validate(helper_body, no_callee)? || !#validate(caller_body, callee_arity)? { return Ok(1); }
            let reservation: Option<Allocation<u8>> = llmlang_allocate_values(#paired);
            let destination = match reservation { Some(owner) => owner, None => return Ok(2) };
            let destination = match #render(helper_body, true, no_callee, destination)? {
                Ok(owner) => owner, Err(error) => return Ok(error),
            };
            let destination = match #render(caller_body, false, callee_arity, destination)? {
                Ok(owner) => owner, Err(error) => return Ok(error),
            };
            llmlang_allocation_into_values(destination)
        } else {
            if !#validate(bytes, no_callee)? { return Ok(1); }
            let reservation: Option<Allocation<u8>> = llmlang_allocate_values(#single);
            let destination = match reservation { Some(owner) => owner, None => return Ok(2) };
            let destination = match #render(bytes, false, no_callee, destination)? {
                Ok(owner) => owner, Err(error) => return Ok(error),
            };
            llmlang_allocation_into_values(destination)
        };
        if <[_]>::len(&output[..]) == 0 { return Ok(1); }
        let mut stdout = match #stdout()? { Ok(file) => file, Err(_) => return Ok(2), };
        match #write(&mut stdout, &output[..])? { Ok(()) => Ok(0), Err(_) => Ok(2), }
    });
    Ok((body, calls.into_iter().collect()))
}

fn item<'a>(file: &'a syn::File, id: &str) -> Result<&'a ItemFn> {
    let symbol = native::source_symbol(id);
    let function = super::reserved_output::linked_item(file, &symbol)?;
    let expected: syn::Signature =
        parse_quote!(fn #symbol() -> core::result::Result<u8, LlmlangError>);
    if function.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
        || !matches!(function.vis, syn::Visibility::Public(_))
    {
        return Err(validation(
            "ordinary frame Rust changed its exact public signature",
        ));
    }
    Ok(function)
}

pub(crate) fn check_drop(file: &syn::File, cleanup: &str, pin: &str) -> Result<()> {
    let record = crate::native_record::symbol(pin);
    let release = native::source_symbol(cleanup);
    let module = quote::format_ident!("llmlang_resource_{}", pin);
    let [module] = super::reserved_output::linked_scope(file, &record)?
        .iter()
        .filter_map(|item| match item {
            Item::Mod(item) if item.ident == module && item.attrs.is_empty() => Some(item),
            _ => None,
        })
        .collect::<Vec<_>>()[..]
    else {
        return Err(validation("ordinary frame lost its emitted File module"));
    };
    let (_, items) = module
        .content
        .as_ref()
        .ok_or_else(|| validation("missing ordinary frame File definitions"))?;
    let expected: Item = parse_quote! {
        impl core::ops::Drop for #record {
            fn drop(&mut self) { #release(self); }
        }
    };
    let drops = items.iter().filter(|item| matches!(item, Item::Impl(implementation)
        if implementation.trait_.as_ref().is_some_and(|(_, path, _)| path.segments.last().is_some_and(|name| name.ident == "Drop"))
        && matches!(implementation.self_ty.as_ref(), syn::Type::Path(path) if path.path.is_ident(&record))))
        .collect::<Vec<_>>();
    if !matches!(drops.as_slice(), [actual] if actual.to_token_stream().to_string() == expected.to_token_stream().to_string())
    {
        return Err(validation(
            "ordinary frame File Drop differs from the exact selected cleanup",
        ));
    }
    Ok(())
}

/// Check the exact set of exported aliases for a public implementation.
/// The selected map comes from target resolution before lowering. Use it
/// independently of the emitted symbol table, including in both directions.
pub(super) fn exports_match(
    selected: &std::collections::BTreeMap<String, String>, emitted: &Value, id: &str,
) -> bool {
    let Some(actual) = emitted.as_object() else { return false };
    let symbol = native::source_symbol(id).to_string();
    let expected: BTreeSet<_> = selected.iter()
        .filter_map(|(name, pin)| (pin == id).then_some(name))
        .collect();
    !expected.is_empty() && expected == actual.iter()
        .filter_map(|(name, value)| (value.as_str() == Some(symbol.as_str())).then_some(name))
        .collect::<BTreeSet<_>>()
}

/// Replay the previous source obligations against the providers reached by the
/// actual linked Rust unit. There is no dependency on an earlier active owner.
pub(crate) fn check_program(
    server: &Server,
    program: &Program,
    package: &Package,
    bindings: &native::CallBindings,
    exports: &std::collections::BTreeMap<String, String>,
    output: &native::Output,
    target: native::Target<'_>,
) -> Result<CheckedOutput> {
    let mut checked = CheckedOutput::default();
    let frames = output
        .calls
        .keys()
        .filter(|id| covers(&package.tables["functions"][*id]))
        .collect::<Vec<_>>();
    if frames.is_empty() {
        return Ok(checked);
    }
    if frames.len() != 1 || target != native::LINUX_X86_64 {
        return Err(validation(
            "ordinary frame requires one exact Linux compiler publication",
        ));
    }
    let id = frames[0];
    let local = program.package();
    let row = local.tables["functions"]
        .get(id)
        .ok_or_else(|| validation("missing owning frame row"))?;
    let function = NamedFunctionText::reopen_ordinary_run_frame(id, row).map_err(validation)?;
    let named = function
        .named_text
        .ok_or_else(|| validation("missing frame named source"))?;
    let signature = local.function_signature(row).map_err(validation)?;
    let report = frame_source_report(
        &local,
        &signature,
        &named.text,
        &function.provided_contract_hash,
        target,
    )?
    .ok_or_else(|| validation("ordinary frame lost its checked source"))?;
    let calls = selected_calls(package, row, bindings, target)?;
    if output.calls[id] != calls.iter().cloned().collect()
        || !exports_match(exports, &output.exports, id)
    {
        return Err(validation(
            "ordinary frame changed its emitted calls or Linux export",
        ));
    }
    let mut dispatch = report.dispatch;
    let validator = &calls[4];
    let renderer = &calls[5];
    let validator_output = output
        .ordinary_validator
        .subjects
        .get(&validator.callee_impl_hash)
        .ok_or_else(|| validation("ordinary frame requires checked validator Rust"))?;
    let renderer_output = output
        .reserved_renderers
        .subjects
        .get(&renderer.callee_impl_hash)
        .ok_or_else(|| validation("ordinary frame requires checked reserved renderer Rust"))?;
    dispatch["validator_publication"] = json!({
        "status": validator_output["status"], "binding": validator.binding.as_ref().map(|b| &b.interface),
        "publication_inputs": program.publication_inputs()?, "output": validator_output,
    });
    dispatch["reserved_storage"]["renderer_publication"] = json!({
        "status": renderer_output["status"], "binding": renderer.binding.as_ref().map(|b| &b.interface),
        "output": renderer_output,
    });
    let (providers, ownership) = replay_io(
        server,
        program,
        &report.version,
        &report.frame.io,
        &report.receive_source,
        &report.ownership_source,
        &dispatch,
    )?;
    let ownership = ownership?;
    if providers["calls"] != serde_json::to_value(&calls[..4])? {
        return Err(validation(
            "ordinary frame Rust differs from replayed I/O providers",
        ));
    }
    let bounds = window_proof::check(
        &dispatch["window_source_hash"],
        &providers["receive_bounds"],
    )?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    crate::frame_validator::ordinary_output::check_error_context(&file)?;
    let emitted = item(&file, id)?;
    inverse::check(&named.text, &calls, &emitted.block)?;
    let cleanup = ownership["cleanup"]["selection"]["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("ordinary frame lost its cleanup pin"))?;
    let pin = ownership["file"]
        .as_str()
        .ok_or_else(|| validation("missing acquired record"))?;
    check_drop(&file, cleanup, pin)?;
    let sha = format!("{:x}", Sha256::digest(output.source.as_bytes()));
    let subject = json!({
        "implementation_hash": id, "body_hash": function.body_hash, "named_record_digest": hash(&named)?,
        "rust_sha256": sha, "item_digest": hash(&emitted.to_token_stream().to_string())?,
        "calls": calls, "providers": providers, "ownership": ownership, "window_bounds": bounds,
        "checked_error_scopes": {
            "stdin": [], "read": ["input"], "validator": ["input"], "renderer": ["input"],
            "stdout": ["input"], "write_all": ["output", "input"],
        },
    });
    checked.subjects.insert(id.clone(), json!({"status": "CHECKED_LINKED_RUST",
        "digest": hash(&("llmlang-ordinary-run-frame-linked-rust/v1", &subject))?, "subject": subject,
    }));
    checked.source_sha256 = Some(sha);
    Ok(checked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exported_aliases_must_match_the_selected_implementation() {
        let id = "a".repeat(64);
        let symbol = native::source_symbol(&id).to_string();
        let mut selected = std::collections::BTreeMap::new();
        assert!(!exports_match(&selected, &json!({}), &id));
        selected.insert("other.driver.accept".into(), id.clone());
        selected.insert("other.driver.again".into(), id.clone());
        let mut emitted = json!({"other.driver.accept": symbol, "other.driver.again": symbol});
        assert!(exports_match(&selected, &emitted, &id));
        emitted["extra.alias"] = json!(symbol);
        assert!(!exports_match(&selected, &emitted, &id));
        emitted["extra.alias"] = json!("another_symbol");
        emitted["other.driver.again"] = json!("wrong_symbol");
        assert!(!exports_match(&selected, &emitted, &id));
        emitted.as_object_mut().unwrap().remove("other.driver.again");
        assert!(!exports_match(&selected, &emitted, &id));
    }

    #[test]
    #[ignore = "requires LLMLANG_COMPILER_CATALOG from current_compiler_catalog_e2e.py"]
    fn renamed_dispatch_requires_the_new_local_interface_keys() -> Result<()> {
        use llmlang_spg::semantic_identity::interface_hash;
        let (_, row, _) = super::super::compiler_input("run_frame", "ordinary_run_frame");
        let root = std::path::PathBuf::from(std::env::var_os("LLMLANG_COMPILER_CATALOG").unwrap());
        let mut package = llmlang_spg::load(
            &root.join("bundle").join(super::super::reserved_output::OWNER),
            crate::VERSIONS, Default::default(),
        ).map_err(validation)?;
        let mut candidate = row.clone();
        let mut source = row["named_text"]["text"].as_str().unwrap().replace(" :: ", "::");
        let block = syn::parse_str(&source).map_err(validation)?;
        let owner = frame::source_owner(&block).map_err(validation)?;
        let paths = frame::dispatch_paths(&block).map_err(validation)?;
        let check = |p: &Package, r: &Value| super::super::check_dispatch_owner(p, &owner, r);
        check(&package, row)?;
        for (old, leaf) in paths.iter().zip(["accept_record", "append_record"]) {
            let name = format!("{owner}.{leaf}");
            source = source.replace(&old.replace('.', "::"), &name.replace('.', "::"));
            candidate["named_text"]["text"] = json!(source);
            assert!(check(&package, &candidate).is_err());
            let (key, api) = crate::changes::local_interface(&package, old)?.unwrap();
            let (key, mut api) = (key.clone(), api.clone());
            let next = interface_hash(&name, api["public_contract_hash"].as_str().unwrap(),
                api["function_signature_hash"].as_str().unwrap()).map_err(validation)?;
            api["name"] = json!(name);
            api["interface_hash"] = json!(next);
            let interfaces = package.tables.get_mut("interfaces").unwrap();
            interfaces.remove(&key);
            interfaces.insert(next.clone(), api);
            assert!(check(&package, &candidate).is_err());
            // Exercise only local resolution, before publication and version hashing.
            for binding in package.tables.get_mut("bindings").unwrap().values_mut() {
                if binding["interface_hash"] == key {
                    binding["interface_hash"] = json!(next);
                }
            }
            check(&package, &candidate)?;
        }
        assert!(check(&package, row).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires LLMLANG_COMPILER_CATALOG from current_compiler_catalog_e2e.py"]
    fn ordinary_frame_rejects_mutated_compiler_input() -> Result<()> {
        let (subject, row, rust) = super::super::compiler_input("run_frame", "ordinary_run_frame");
        let file = syn::parse_file(rust).map_err(validation)?;
        let id = subject["implementation_hash"].as_str().unwrap();
        let actual = item(&file, id)?;
        assert_eq!(
            subject["item_digest"],
            hash(&actual.to_token_stream().to_string())?
        );
        let function = NamedFunctionText::reopen_ordinary_run_frame(id, row).map_err(validation)?;
        let named = function.named_text.expect("named frame");
        assert_eq!(subject["named_record_digest"], hash(&named)?);
        let named = named.text.as_str();
        let calls: [ResolvedCall; 6] = serde_json::from_value(subject["calls"].clone())?;
        inverse::check(named, &calls, &actual.block)?;
        for index in 0..calls.len() {
            let mut changed = calls.clone();
            changed[index].binding.as_mut().unwrap().interface.name = "other.channel.operation".into();
            assert!(inverse::check(named, &changed, &actual.block).is_err());
            changed[index].binding = None;
            assert!(inverse::check(named, &changed, &actual.block).is_err());
        }
        let recorded = actual.block.to_token_stream().to_string();
        for (original, replacement) in [
            ("& mut input", "& input"),
            ("& mut stdout", "& mut input"),
            ("return Ok (error)", "return Ok (0)"),
            ("None => return Ok (2)", "None => return Ok (0)"),
            ("Interrupted) => continue", "Interrupted) => break"),
        ] {
            let changed = recorded.replacen(original, replacement, 1);
            assert_ne!(changed, recorded, "missing control {original}");
            assert!(inverse::check(
                named,
                &calls,
                &syn::parse_str(&changed).map_err(validation)?
            )
            .is_err());
        }
        let cleanup = subject["ownership"]["cleanup"]["selection"]["impl_hash"]
            .as_str()
            .expect("captured cleanup");
        let pin = subject["ownership"]["file"].as_str().unwrap();
        check_drop(&file, cleanup, pin)?;
        let cleanup_call = format!("{} (self)", native::source_symbol(cleanup));
        let changed = rust.replacen(&cleanup_call, "wrong_release (self)", 1);
        assert_ne!(changed, rust);
        assert!(check_drop(
            &syn::parse_file(&changed).map_err(validation)?,
            cleanup,
            pin
        )
        .is_err());
        Ok(())
    }
}
