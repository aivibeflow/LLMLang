//! U018 comparison for the archived owned UTF-8 compositions.
use super::{
    changes, native, obligations,
    native_projection::{shipped, PACKAGES},
    stdlib_projection::{allocation, append_bytes, module, require_item, EXTEND, EXTEND_CONTRACT, EXTEND_ID},
    stdlib_vector_comparison::{trap_reference, TRAP},
    validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{owned_text::Form, DirectCall, PackageCall},
    named_function_text::NamedFunctionText,
    semantic_identity::body_hash,
    FunctionSignature,
};
use quote::{quote, ToTokens};
use std::{collections::BTreeMap, path::Path};

const COPY: &str = "a99aa23562eb5b5f924cb4f721ea1e926a6a3fd8e2efb03969d7e4fc1e23ebc5";
const PUSH_STR: &str = "a7cedd432820a5eef73152cf93c25973a5bd635d07a83ca0c1671559a97f4215";
const PUSH_CHAR: &str = "fa1dcbe1e4db0cd3070a4c231ea00a9dbca27ef49368a1cd38adc5a054c3fed7";
const COPY_CONTRACT: &str = "1d4f04babc457977525fa30308c7038cb04bb395a00c43bb1a670a6099536165";
const PUSH_STR_CONTRACT: &str = "d3ce7cd882347edc8e9e8edde3542f443991975eada82669772ff9dbb67fe2ce";
const PUSH_CHAR_CONTRACT: &str = "9bf74c101e61ea679878f2913c838383f3c2789cafa951f6e97991fd36809325";

/// Compare each emitted runtime function with its expected Rust definition.
fn runtime_functions(allocation: &[syn::Item], expected: impl IntoIterator<Item = syn::ItemFn>) -> Result<()> {
    for item in expected {
        let symbol = &item.sig.ident;
        require_item(allocation, item.to_token_stream()).map_err(|error| {
            let actual = allocation.iter().find_map(|item| match item {
                syn::Item::Fn(function) if function.sig.ident == *symbol => Some(function.to_token_stream().to_string()),
                _ => None,
            });
            validation(format!("{}; emitted {actual:?}", error.message))
        })?;
    }
    Ok(())
}

/// Check the shared allocation runtime and its owned UTF-8 conversion.
pub(super) fn utf8_allocation(items: &[syn::Item]) -> Result<&[syn::Item]> {
    allocation(items)?;
    let allocation = module(items, "allocation")?;
    runtime_functions(allocation, [
        syn::parse_quote! {
            pub(super) fn llmlang_allocate_values_or_abort<T>(capacity: usize) -> Allocation<T> {
                Allocation { initialized: Vec::with_capacity(capacity), capacity }
            }
        },
        syn::parse_quote! {
            pub(super) fn llmlang_allocation_into_utf8(owner: Allocation<u8>,) -> Result<String, Allocation<u8>> {
                let Allocation { initialized, capacity } = owner;
                String::from_utf8(initialized).map_err(|error| Allocation {
                    initialized: error.into_bytes(),
                    capacity,
                })
            }
        },
    ])?;
    Ok(allocation)
}

/// Match the text-only operations reached by the archived providers.
fn runtime(items: &[syn::Item]) -> Result<()> {
    require_item(items, quote!(type Utf8<'a> = &'a str;))?;
    runtime_functions(utf8_allocation(items)?, [
        syn::parse_quote! {
            pub(super) fn llmlang_allocation_reserve<T>(owner: &mut Allocation<T>, additional: usize) {
                owner.initialized.reserve(additional);
                owner.capacity = owner.initialized.capacity();
            }
        },
        syn::parse_quote! {
            pub(super) fn llmlang_text_bytes(text: &str) -> &[u8] { text.as_bytes() }
        },
        syn::parse_quote! {
            pub(super) fn llmlang_text_encode_scalar(value: char, bytes: &mut [u8; 4]) -> &str {
                value.encode_utf8(bytes)
            }
        },
        syn::parse_quote! {
            pub(super) fn llmlang_text_take_bytes(text: &mut String) -> Allocation<u8> {
                let initialized = std::mem::take(text).into_bytes();
                let capacity = initialized.capacity();
                Allocation { initialized, capacity }
            }
        },
    ])
}

/// Match historical lowering including both failure sites and the consumed owner.
fn historical(file: &syn::File) -> Result<()> {
    let [copy, push_str, push_char, append, trap] = [COPY, PUSH_STR, PUSH_CHAR, EXTEND_ID, TRAP].map(native::source_symbol);
    runtime(&file.items)?;
    require_item(&file.items, quote!(fn #trap() -> ! { std::process::abort() }))?;
    require_item(&file.items, append_bytes(&append).to_token_stream())?;
    let expected: [syn::ItemFn; 3] = [
        syn::parse_quote! {
            pub fn #copy(value: Utf8<'_>) -> String {
                let bytes = llmlang_text_bytes(value);
                let mut owner: Allocation<u8> = llmlang_allocate_values_or_abort(<[_]>::len(&(bytes)[..]));
                if !#append(&mut owner, &(bytes)[..]) { #trap(); }
                match llmlang_allocation_into_utf8(owner) {
                    Ok(text) => text,
                    Err(_) => #trap(),
                }
            }
        },
        syn::parse_quote! {
            pub fn #push_str(value: &mut String, other: Utf8<'_>) -> () {
                let bytes = llmlang_text_bytes(other);
                let mut owner = llmlang_text_take_bytes(value);
                llmlang_allocation_reserve(&mut owner, <[_]>::len(&(bytes)[..]));
                if !#append(&mut owner, &(bytes)[..]) { #trap(); }
                *value = match llmlang_allocation_into_utf8(owner) {
                    Ok(text) => text,
                    Err(_) => #trap(),
                };
            }
        },
        syn::parse_quote! {
            pub fn #push_char(value: &mut String, other: char) -> () {
                let mut buffer = [0u8; 4];
                let encoded = llmlang_text_encode_scalar(other, &mut buffer);
                #push_str(value, encoded);
            }
        },
    ];
    for item in expected {
        let symbol = item.sig.ident.clone();
        let actual = super::framing_projection::emitted(file, symbol.clone())?;
        if actual.to_token_stream().to_string() != item.to_token_stream().to_string() {
            return Err(validation(format!("changed historical text lowering for {symbol}: {}", actual.to_token_stream())));
        }
    }
    Ok(())
}

/// Project the exact historical text form with its original provider requirements.
fn candidate(form: Form, signature: &FunctionSignature, source: &str, trap: &PackageCall) -> Result<String> {
    let (pin, contract, trap) = if form == Form::PushChar {
        (PUSH_STR, PUSH_STR_CONTRACT, None)
    } else {
        (EXTEND_ID, EXTEND_CONTRACT, Some(trap.clone()))
    };
    let provider = DirectCall { impl_hash: pin.into(), required_contract_hash: contract.into() };
    let (_, canonical) = NamedFunctionText::from_owned_text(source, signature, provider, trap).map_err(validation)?;
    body_hash(&canonical).map_err(validation)
}

/// Resolve the three archived text functions and check their exact call closure.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let program = shipped("stdlib", package)?;
    let state = super::tests::private_state_directory();
    let mut server = Server::open(state.path())?;
    for name in program.manifest.dependencies.keys() {
        let (dependency, id) = Server::load_snapshot(&Path::new(PACKAGES).join(name))?;
        server.state.snapshots.insert(id, dependency);
    }
    let builtin = server.state.snapshots.values().find(|dependency| dependency.name == "builtin")
        .ok_or_else(|| validation("missing historical text builtin dependency"))?;
    let trap = trap_reference(package, builtin)?;
    let linked = server.combined_package(&program)?;
    let bindings = server.native_catalogs(&program)?;
    let owners = server.native_owners(&program, &linked)?;
    let catalog = Server::native_catalog(&program)?;
    let operations = [
        ("stdlib.to_owned", COPY, COPY_CONTRACT, &["text::bytes", "allocation::values", "slice::len", "allocation::into_utf8"][..]),
        ("stdlib.push_str", PUSH_STR, PUSH_STR_CONTRACT, &["text::bytes", "text::take_bytes", "allocation::reserve", "slice::len", "allocation::into_utf8"]),
        ("stdlib.push_char", PUSH_CHAR, PUSH_CHAR_CONTRACT, &["text::encode_scalar"]),
        (EXTEND, EXTEND_ID, EXTEND_CONTRACT, &["allocation::capacity", "allocation::len", "allocation::push", "slice::len"]),
    ];
    let mut exports = BTreeMap::new();
    for (name, id, contract, intrinsics) in operations {
        let binding = &catalog[name];
        let (scope, selected) = binding.select(native::LINUX_X86_64, &package.tables["functions"])?;
        let row = &package.tables["functions"][id];
        let signature = package.function_signature(row).map_err(validation)?;
        let version = &package.manifest.language_version;
        if scope != ("", "") || selected != id || binding.pin.required_contract_hash != contract
            || row["provided_contract_hash"] != contract
            || changes::function_identity(&signature.typed, &row["canonical_body"], contract, scope)? != id
            || !intrinsics.iter().all(|name| native::collection_operation_is_intrinsic(name, version, &bindings.interfaces[id]))
        {
            return Err(validation(format!("changed historical text resolution for {name}")));
        }
        changes::check_exact_function_contract(package, contract)?;
        exports.insert(name.to_owned(), id.to_owned());
    }
    let output = native::lower("stdlib", &linked, &exports, &bindings, &owners, native::LINUX_X86_64,
        None, None, None)?;
    let archived = package.tables["verification_obligations"].iter().filter(|(_, row)| {
        row["kind"] == "call_compatibility" && exports.values().any(|id| row["caller_impl_hash"] == *id)
    }).map(|(key, row)| (key.clone(), row.clone())).collect::<BTreeMap<_, _>>();
    if output.executable || !output.imports.is_empty() || output.calls.len() != 5
        || archived.len() != 5 || obligations::rows(&linked, &output.calls)? != archived
    {
        return Err(validation("changed historical text call obligations"));
    }
    historical(&syn::parse_file(&output.source).map_err(validation)?)?;

    // Reproduce with tests/stdlib_owned_text_reference.py.
    [
        (COPY, Form::Copy, "7516696d9294737ca62aca768586a998c9fc77119f0d2877bfcadfbff960d4c4"),
        (PUSH_STR, Form::Append, "ee137afd8bcd8baa3a16c729fa5da7aaddecd7f5d7aa82eb45d35d6db42339e7"),
        (PUSH_CHAR, Form::PushChar, "c679159bfd5e950a9730b0c5a8884a81357532ffa2b575716b3afaab68b6ce36"),
    ].into_iter().map(|(id, form, expected)| {
        let row = &package.tables["functions"][id];
        let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing historical text source"))?;
        let signature = package.function_signature(row).map_err(validation)?;
        if Form::of_signature(&signature) != Some(form) {
            return Err(validation("changed historical text signature"));
        }
        Ok((id.to_owned(), (expected.into(), candidate(form, &signature, source, &trap)?)))
    }).collect()
}

/// Reject a changed allocation failure, ownership transfer or scalar buffer.
#[test]
fn shipped_owned_text_keeps_byte_borrows_moves_and_traps() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(PACKAGES).join("stdlib"))?.0.package();
    for (historical, projected) in compare(&package)?.values() {
        assert_eq!(historical, projected);
    }
    let builtin = Server::load_snapshot(&Path::new(PACKAGES).join("builtin"))?.0;
    let trap = trap_reference(&package, &builtin)?;
    for (id, form, before, after) in [
        (COPY, Form::Copy, "Err(_) => builtin::trap()", "Err(_) => value"),
        (PUSH_STR, Form::Append, "allocation::into_utf8(owner)", "allocation::into_utf8(&owner)"),
        (PUSH_CHAR, Form::PushChar, "[0u8; 4]", "[0u8; 3]"),
    ] {
        let row = &package.tables["functions"][id];
        let signature = package.function_signature(row).map_err(validation)?;
        let source = row["canonical_body"].as_str().unwrap();
        let changed = source.replace(before, after);
        assert_ne!(changed, source);
        assert!(candidate(form, &signature, &changed, &trap).is_err());
    }
    Ok(())
}
