//! Compile the ordinary ADR-059 bindings from the comparison ASTs only.
//! Neither the transient Rust libraries nor the consumer rows are published.
use super::*;
use crate::{Program, Server};
use llmlang_spg::{
    canonical_ast::{syscall_adapter::call_sites, PackageCall},
    semantic_identity::SemanticFunction,
};

type Links = BTreeMap<(String, PackageCall), String>;

fn ordinary(
    function: &SemanticFunction,
    links: &Links,
    binding: &InterfacePin,
    selected: &str,
) -> Result<(u16, usize)> {
    function.validate().map_err(validation)?;
    let node = &function.canonical_body["body"];
    let sites = call_sites(node).map_err(validation)?;
    if node["transfer"]["kind"] != "return" {
        return Err(validation("dedicated continuation has no ordinary wrapper"));
    }
    let call: PackageCall = serde_json::from_value(sites[0].1.clone()).map_err(validation)?;
    if (function.arch.as_str(), function.os.as_str()) != LINUX_X86_64
        || binding.interface_hash != call.required_interface_hash
        || binding.required_contract_hash != call.required_contract_hash
        || links.get(&(function.impl_hash.clone(), call)).map(String::as_str) != Some(selected)
    {
        return Err(validation("missing or substituted syscall link"));
    }
    // The codec requires a contiguous parameter prefix and six slots.
    let arity = node["words"]
        .as_array()
        .unwrap()
        .iter()
        .take_while(|word| word["kind"] != "zero")
        .count();
    Ok((node["number_operand"].as_u64().unwrap() as u16, arity))
}

pub(crate) fn compile_bound(
    source: &Program,
    functions: &BTreeMap<String, SemanticFunction>,
    converted: &Program,
    links: &Links,
) -> Result<()> {
    let catalog = Server::native_catalog(converted)?;
    let binding = catalog
        .get("builtin.syscall")
        .ok_or_else(|| validation("missing syscall export"))?;
    let (scope, selected) = binding.select(LINUX_X86_64, &converted.tables["functions"])?;
    if converted.name != BUILTIN
        || !converted.unified
        || scope != LINUX_X86_64
        || crate::unified_source::primitive_name(&converted.tables["functions"][selected])?
            != Some(builtin::SYSCALL)
    {
        return Err(validation("wrong syscall provider"));
    }
    let directory = crate::tests::private_state_directory();
    let server = Server::open(directory.path())?;
    let provider = converted.package();
    let mut output = lower(
        BUILTIN,
        &provider,
        &BTreeMap::from([("builtin.syscall".into(), selected.into())]),
        &server.native_catalogs(converted)?,
        &server.native_owners(converted, &provider)?,
        LINUX_X86_64,
        None,
        None,
        None,
    )?;
    let target = source_symbol(selected);
    if output.executable
        || !output.imports.is_empty()
        || output.exports != json!({"builtin.syscall": target.to_string()})
        || output.calls != BTreeMap::from([(selected.to_owned(), BTreeSet::new())])
    {
        return Err(validation("unexpected builtin emission closure"));
    }

    let mut emitted = BTreeSet::new();
    for (export, entry) in Server::native_catalog(source)? {
        let (_, old) = entry.select(LINUX_X86_64, &source.tables["functions"])?;
        let function = functions
            .get(old)
            .ok_or_else(|| validation("missing canonical adapter"))?;
        let (number, arity) = ordinary(function, links, &binding.pin, selected)?;
        let name = export
            .strip_prefix("syscalls.")
            .filter(|s| identifier(s))
            .ok_or_else(|| validation("unexpected syscall export"))?;
        let metadata = &source.tables["functions"][old];
        let hash = &function.function_signature_hash;
        let text = source.tables["function_signatures"][hash]["function_signature_content"]
            .as_str()
            .ok_or_else(|| validation("missing adapter signature"))?;
        let signature = llmlang_spg::resolve_function_signature(&source.manifest, hash, text)
            .map_err(validation)?
            .typed;
        if metadata["function_signature_hash"] != function.function_signature_hash
            || entry.pin.required_contract_hash != function.provided_contract_hash
            || signature["result"] != "AbiResult"
            || signature["parameters"].as_array().map(Vec::len) != Some(arity)
            || !emitted.insert(&function.impl_hash)
        {
            return Err(validation("inconsistent syscall export"));
        }
        let symbol = format_ident!("llmlang_syscall_{}__{}", name, function.impl_hash);
        let wrapper = emit_syscall_wrapper(&symbol, &target, number, arity);
        let item: syn::ItemFn = syn::parse_str(&wrapper).map_err(validation)?;
        assert_eq!(item.sig.ident, symbol);
        assert_eq!(item.sig.inputs.len(), arity);
        assert!(matches!(item.vis, syn::Visibility::Public(_)) && item.sig.unsafety.is_some());
        output.source.push_str(&wrapper);
        if emitted.len() == 1 {
            assert!(ordinary(function, &Links::new(), &binding.pin, selected).is_err());
            let key = links.keys().find(|(id, _)| id == &function.impl_hash).unwrap();
            let (_, trap) =
                catalog["builtin.trap"].select(LINUX_X86_64, &converted.tables["functions"])?;
            let swapped = Links::from([(key.clone(), trap.into())]);
            assert!(ordinary(function, &swapped, &binding.pin, selected).is_err());
        }
    }
    assert_eq!(emitted.len(), 355);
    assert_eq!(links.len(), emitted.len());
    assert_eq!(functions.len(), emitted.len() + 3);
    let mut excluded = BTreeSet::new();
    for function in functions.values().filter(|f| !emitted.contains(&f.impl_hash)) {
        assert_eq!(
            ordinary(function, links, &binding.pin, selected)
                .unwrap_err()
                .message,
            "dedicated continuation has no ordinary wrapper"
        );
        excluded.insert(
            function.canonical_body["body"]["number_operand"]
                .as_u64()
                .unwrap(),
        );
    }
    assert_eq!(excluded, BTreeSet::from([15, 58, 335]));
    for (name, optimize) in [("libadapters_o0.rlib", false), ("libadapters_o3.rlib", true)] {
        let path = directory.path().join(name);
        compile(&output, &path, LINUX_X86_64, false, optimize, None)?;
        assert!(fs::metadata(path)?.len() > 0);
    }
    Ok(())
}
