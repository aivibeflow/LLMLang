//! Compare the archived Linux File transfers and standard streams at the reviewed syscall interfaces.
use super::{
    framing_projection::emitted,
    native, obligations,
    stdio_entry_projection::{load_dependencies, STDLIB, SYSCALLS},
    validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{PackageCall, AST_ENCODING_VERSION},
    named_function_text::NamedFunctionText,
    semantic_identity::{body_hash, interface_hash},
};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{parse_quote, Item, ItemFn};

#[path = "stdio_acquisition_projection.rs"]
mod acquisition;
#[path = "stdio_transfer_projection/read_exact.rs"]
mod read_exact;
mod seek;
mod darwin_open;
mod darwin_stdio;
mod darwin_transfer;

const FILE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
const ACCESS: &str = "04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b";
const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const READ: &str = "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc";
const WRITE: &str = "76aa5e88d18e07ff8ca9c2171c27413f339ed6b9533191f5e12bf5d8e8e35b34";
const RAW: &str = "19658493cb4c10f2de01323bd32426b74f36e3e869b080e9de3f50b26b3fded7";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

/// Check the complete archived Linux File owner, cleanup, and close call.
pub(super) fn check_archived_linux_file_owner(file: &syn::File) -> Result<()> {
    acquisition::check_file_owner(file)
}

/// Compare the selected File operations from their historical dependency closure.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let dir = super::tests::private_state_directory();
    let mut server = Server::open(dir.path())?;
    load_dependencies(&mut server)?;
    let stdlib = &server.state.snapshots[STDLIB];
    let provider = &server.state.snapshots[SYSCALLS];
    if stdlib.manifest != package.manifest || stdlib.tables != package.tables {
        return Err(validation("expected the shipped File transfer archive"));
    }
    let target = native::LINUX_X86_64;
    let catalog = Server::native_catalog(stdlib)?;
    let roots: BTreeMap<String, String> = [
        ("stdlib.io.read".into(), READ.into()),
        ("stdlib.io.write".into(), WRITE.into()),
        (read_exact::NAME.into(), read_exact::IMPLEMENTATION.into()),
        (seek::NAME.into(), seek::IMPLEMENTATION.into()),
    ]
    .into_iter()
    .chain(
        acquisition::ROOTS
            .into_iter()
            .chain([acquisition::EXPLICIT_CLOSE])
            .map(|(name, implementation)| (name.to_owned(), implementation.to_owned())),
    )
    .collect();
    for (name, implementation) in &roots {
        if catalog[name].select(target, &package.tables["functions"])?
            != (target, implementation.as_str())
        {
            return Err(validation(format!("changed archived {name} selection")));
        }
    }
    let linked = server.validate(stdlib)?;
    let output = native::lower(
        "stdlib",
        &linked,
        &roots,
        &server.native_catalogs(stdlib)?,
        &server.native_owners(stdlib, &linked)?,
        target,
        None,
        None,
        None,
    )?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let providers = Server::native_catalog(provider)?;
    let provider = provider.package();
    let mut pairs = BTreeMap::new();
    for (caller, operation, syscall, number, buffer, active_pin) in [
        (
            READ,
            "read",
            "3c031b9d4aeaeabca997a31c3b7210f6c4631d06176e3a1ed3ca1d73007ee04e",
            0u16,
            "WriteBuffer",
            "68b526b5059f7a948be2372868046e3b5d74159c0427b564237bf12bfec0fa91",
        ),
        (
            WRITE,
            "write",
            "964206d68d5b014cbed8f8e84a1e256e89f3202e777b22cabbf7836c662edc88",
            1u16,
            "ReadBuffer",
            "ac9e194923f7bb1ba295f2d036683ca3b5c3abaaeae7235b41f76eca3018252a",
        ),
    ] {
        let name = format!("syscalls.{operation}");
        require_edge(
            package,
            &linked,
            &output,
            caller,
            syscall,
            &providers[&name],
        )?;
        let wrapper = three_word_wrapper(&file, operation, syscall, number)?;
        let reference = current_requirement(
            &provider,
            syscall,
            &name,
            &format!("(fd: U32, buf: {buffer}<count>, count: Usize) -> AbiResult"),
            &format!("(fd: U32, buf: {buffer}<count>, count: USize) -> I64"),
            active_pin,
        )?;
        let historical = historical_body(&file, caller, wrapper, operation, &reference)?;
        let row = &package.tables["functions"][caller];
        let signature = package.function_signature(row).map_err(validation)?;
        let source = row["canonical_body"]
            .as_str()
            .ok_or_else(|| validation("missing archived File transfer source"))?;
        let altered = source.replace("PermissionDenied", "Interrupted");
        let (_, changed) =
            NamedFunctionText::from_file_transfer(&altered, &signature, reference.clone())
                .map_err(validation)?;
        let (_, named) = NamedFunctionText::from_file_transfer(source, &signature, reference)
            .map_err(validation)?;
        let before = body_hash(&historical).map_err(validation)?;
        if body_hash(&changed).map_err(validation)? == before {
            return Err(validation(
                "the File transfer comparison ignored the changed errno variant",
            ));
        }
        pairs.insert(
            caller.into(),
            (before, body_hash(&named).map_err(validation)?),
        );
    }
    for (implementation, pair) in
        acquisition::compare(package, &linked, &provider, &providers, &output, &file)?
    {
        if pairs.insert(implementation, pair).is_some() {
            return Err(validation("duplicate archived File operation"));
        }
    }
    if pairs
        .insert(
            read_exact::IMPLEMENTATION.into(),
            read_exact::compare(package, &linked, &catalog, &output, &file)?,
        )
        .is_some()
    {
        return Err(validation("duplicate archived read_exact comparison"));
    }
    if pairs.insert(
        seek::IMPLEMENTATION.into(),
        seek::compare(package, &linked, &provider, &providers, &output, &file)?,
    ).is_some() {
        return Err(validation("duplicate archived seek comparison"));
    }
    if pairs.insert(
        read_exact::DARWIN_IMPLEMENTATION.into(),
        read_exact::compare_darwin(package, &server)?,
    ).is_some() {
        return Err(validation("duplicate archived Darwin read_exact comparison"));
    }
    if pairs.insert(
        acquisition::DARWIN_DISPOSE.into(),
        acquisition::compare_darwin_dispose(package, &server)?,
    ).is_some() {
        return Err(validation("duplicate archived Darwin disposal comparison"));
    }
    if pairs.insert(
        seek::DARWIN_IMPLEMENTATION.into(),
        seek::compare_darwin(package, &server)?,
    ).is_some() {
        return Err(validation("duplicate archived Darwin seek comparison"));
    }
    if pairs.insert(
        acquisition::darwin_close::IMPLEMENTATION.into(),
        acquisition::darwin_close::compare(package, &server)?,
    ).is_some() {
        return Err(validation("duplicate archived Darwin File close comparison"));
    }
    for (implementation, comparison) in darwin_transfer::compare(package, &server)? {
        if pairs.insert(implementation, comparison).is_some() {
            return Err(validation("duplicate archived Darwin File transfer comparison"));
        }
    }
    for (implementation, comparison) in darwin_stdio::compare(package, &server)? {
        if pairs.insert(implementation, comparison).is_some() {
            return Err(validation("duplicate archived Darwin stdio acquisition comparison"));
        }
    }
    if pairs.insert(
        darwin_open::IMPLEMENTATION.into(),
        darwin_open::compare(package, &server)?,
    ).is_some() {
        return Err(validation("duplicate archived Darwin File open comparison"));
    }
    Ok(pairs)
}

/// Reproduce the one archived call obligation for the selected Linux binding.
fn require_edge(
    package: &Package,
    linked: &Package,
    output: &native::Output,
    caller: &str,
    callee: &str,
    binding: &native::InterfaceBinding,
) -> Result<()> {
    require_edge_contract(
        package, linked, output, caller, callee, binding, CONTRACT, native::LINUX_X86_64,
    )
}

/// Reproduce the call obligation for the selected archive target and requirement.
fn require_edge_contract(
    package: &Package,
    linked: &Package,
    output: &native::Output,
    caller: &str,
    callee: &str,
    binding: &native::InterfaceBinding,
    required_contract: &str,
    target: native::Target<'_>,
) -> Result<()> {
    let edges = output
        .calls
        .get(caller)
        .ok_or_else(|| validation("missing archived File call"))?;
    let stored = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == caller)
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    if edges.len() != 1
        || !edges.iter().any(|edge| {
            edge.callee_impl_hash == callee
                && edge.required_contract_hash == required_contract
                && edge
                    .binding
                    .as_ref()
                    .is_some_and(|found| {
                        found.interface == binding.pin
                            && (found.target_arch.as_str(), found.target_os.as_str()) == target
                            && (found.binding_arch.as_str(), found.binding_os.as_str()) == target
                    })
        })
        || obligations::rows(linked, &BTreeMap::from([(caller.into(), edges.clone())]))? != stored
        || binding.select(target, &linked.tables["functions"])? != (target, callee)
    {
        return Err(validation(format!(
            "changed archived File call obligation for {caller}"
        )));
    }
    Ok(())
}

/// Check the historical Linux wrapper's three operands and signed native result.
fn three_word_wrapper(
    file: &syn::File,
    operation: &str,
    syscall: &str,
    number: u16,
) -> Result<syn::Ident> {
    let raw = native::source_symbol(RAW);
    let wrapper = format_ident!("llmlang_syscall_{operation}__{syscall}");
    let expected: ItemFn = parse_quote! {
        pub unsafe fn #wrapper(word_0: usize, word_1: usize, word_2: usize) -> isize {
            unsafe { #raw(#number as usize, word_0, word_1, word_2, 0, 0, 0) }
        }
    };
    if emitted(file, wrapper.clone())?
        .to_token_stream()
        .to_string()
        != expected.to_token_stream().to_string()
    {
        return Err(validation(format!(
            "changed archived {operation} ABI wrapper"
        )));
    }
    Ok(wrapper)
}

/// Restamp a checked historical syscall prototype to its reviewed current interface.
fn current_requirement(
    provider: &Package,
    syscall: &str,
    name: &str,
    old: &str,
    active: &str,
    active_pin: &str,
) -> Result<PackageCall> {
    let row = &provider.tables["functions"][syscall];
    let signature = provider.function_signature(row).map_err(validation)?;
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != old
        || row["provided_contract_hash"] != CONTRACT
    {
        return Err(validation(format!("changed archived {name} signature")));
    }
    let active =
        llmlang_spg::parse_function_signature(&provider.manifest, active).map_err(validation)?;
    let signature = Package::empty(provider.manifest.clone())
        .stage_function_signature(&active.typed)
        .map_err(validation)?;
    if signature != active_pin {
        return Err(validation(format!("changed reviewed {name} signature")));
    }
    Ok(PackageCall {
        package_slot: "syscalls".into(),
        qualified_interface: name.into(),
        required_interface_hash: interface_hash(name, CONTRACT, &signature).map_err(validation)?,
        required_contract_hash: CONTRACT.into(),
        function_signature_hash: signature,
    })
}

/// Find a unique emitted owner function, at the root or in its record namespace.
fn owner_function<'a>(file: &'a syn::File, symbol: &syn::Ident) -> Result<&'a syn::ItemFn> {
    let mut items = file
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Mod(module) => module.content.as_ref().map(|(_, items)| items),
            _ => None,
        })
        .flatten()
        .chain(file.items.iter())
        .filter_map(|item| match item {
            Item::Fn(function) if function.sig.ident == *symbol => Some(function),
            _ => None,
        });
    match (items.next(), items.next()) {
        (Some(item), None) => Ok(item),
        _ => Err(validation(format!(
            "missing or duplicated owner function {symbol}"
        ))),
    }
}

/// Recognize the complete historical Rust body, then independently encode its observable branches.
fn historical_body(
    file: &syn::File,
    caller: &str,
    wrapper: syn::Ident,
    operation: &str,
    reference: &PackageCall,
) -> Result<Value> {
    const OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
    let symbol = native::source_symbol(caller);
    let item = owner_function(file, &symbol)?;
    let file_type = format_ident!("Record_{FILE}");
    let access_type = format_ident!("Constant_{ACCESS}");
    let error = format_ident!("Constant_{ERROR}");
    let outcome = format_ident!("Constant_{OUTCOME}");
    let errno = quote! {
        if result < 0i64 {
            return Err(match result {
                -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                -4i64 => #error::Interrupted,
                -28i64 | -122i64 => #error::StorageFull,
                -38i64 | -95i64 => #error::Unsupported,
                _ => #error::Other,
            });
        }
    };
    let read = caller == READ;
    let expected: ItemFn = if read {
        parse_quote! {
            pub fn #symbol(file: &mut #file_type, dst: &mut [u8]) -> core::result::Result<#outcome, #error> {
                let count = <[_]>::len(&(dst)[..]);
                if count == 0 { return Ok(#outcome::EmptyRequest); }
                if file.access == #access_type::WriteOnly { return Err(#error::InvalidAccess); }
                let result = unsafe { unsafe {
                    #wrapper(((file).__llmlang_resource_get() as u32) as usize,
                        (dst) as *mut _ as *mut u8 as usize, (count) as usize)
                } } as i64;
                #errno
                if result == 0i64 { return Ok(#outcome::Eof); }
                Ok(#outcome::Bytes(result as u64))
            }
        }
    } else {
        parse_quote! {
            pub fn #symbol(file: &mut #file_type, src: &[u8]) -> core::result::Result<u64, #error> {
                let count = <[_]>::len(&(src)[..]);
                if count == 0 { return Ok(0u64); }
                if file.access == #access_type::ReadOnly { return Err(#error::InvalidAccess); }
                let result = unsafe { unsafe {
                    #wrapper(((file).__llmlang_resource_get() as u32) as usize,
                        (src) as *const _ as *const u8 as usize, (count) as usize)
                } } as i64;
                #errno
                if result == 0i64 { return Err(#error::WriteZero); }
                Ok(result as u64)
            }
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed archived File {operation} emission: {}",
            item.to_token_stream()
        )));
    }
    let borrow = if read {
        "exclusive_parameter"
    } else {
        "shared_parameter"
    };
    let zero = if read { "eof" } else { "write_zero" };
    let mut body = json!({
        "kind": format!("file_{operation}"), "record": {"struct_impl_hash": FILE},
        "access": {"constant_hash": ACCESS}, "error": {"constant_hash": ERROR},
        (operation): {"kind": "package_call", "reference": reference},
        "operands": [{"descriptor_parameter": 0}, {(borrow): 1}, {"length_parameter": 1}],
        "exits": ["empty_request", "invalid_access", "errno", zero, "bytes"],
        "errno": [
            {"values": [-1, -13, -30], "variant": "PermissionDenied"},
            {"values": [-4], "variant": "Interrupted"},
            {"values": [-28, -122], "variant": "StorageFull"},
            {"values": [-38, -95], "variant": "Unsupported"},
        ],
        "otherwise": "Other",
    });
    if read {
        body["outcome"] = json!({"constant_hash": OUTCOME});
    }
    Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": body}))
}
