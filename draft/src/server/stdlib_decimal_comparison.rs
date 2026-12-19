//! U018 comparison for the archived decimal record and owned Text compositions.
use super::{
    bootstrap_path::CONTRACT,
    changes, native, obligations,
    native_projection::{shipped, PACKAGES},
    stdlib_owned_text_comparison::utf8_allocation,
    stdlib_projection::{historical as historical_traversal, module, require_item, DIGITS, DIGIT_TYPE, EXTEND, EXTEND_CONTRACT, EXTEND_ID, WRITE},
    stdlib_vector_comparison::{trap_reference, TRAP},
    validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{AstEnvelope, BodyType, BorrowRole, DirectCall, PackageCall, RecordCallSignature, ScalarType},
    named_function_text::{NamedFunctionText, ScalarReference},
    semantic_identity::body_hash, FunctionSignature,
};
use quote::{format_ident, quote, ToTokens};
use std::{collections::BTreeMap, path::Path};

const DISPLAY: &str = "stdlib.to_string";
const TEXT: &str = "12fb5c4641175ecbef8c243b30908ae9d03437b1eb9b201ec39774daf0be96f6";
const CONSTRUCT: &str = "stdlib.decimal_digits";
const WRAP: &str = "stdlib.write_decimal";
const CONSTRUCTOR: &str = "9d5c2d551c6ef2bc1c1114da27fab94e53e29b302d5250751727eff21a265f1d";
const WRITER: &str = "45e131cf8d505ee46648823a68726e9e23516321bc9dafb952566985965cfcb4";
const WRAPPER: &str = "7ecf5a08feef09ccc810db838de1de009ca5f09d0f2ab7872df0197c09d789f5";
const CONSTRUCTOR_CONTRACT: &str = "7acae13825412d0d98d8332c2dd50b2339bfc4d554834df08611aeb393b0a2f7";
const WRITER_CONTRACT: &str = "40c9a35a794d8f2f0ced272f2fb4c5f4653fee5c9e72d85bc9dd7273a8aaa3e7";

/// Retain the original calls and positions in the typed record composition.
fn references() -> Vec<ScalarReference> {
    let record = BodyType::Record(DIGIT_TYPE.into());
    let (word, index) = (BodyType::Scalar(ScalarType::U64), BodyType::Scalar(ScalarType::Usize));
    let destination = BodyType::Sequence {
        role: BorrowRole::Exclusive, element: Box::new(BodyType::Scalar(ScalarType::U8)),
    };
    [
        (WRITER, WRITER_CONTRACT, vec![destination, record.clone()], index),
        (CONSTRUCTOR, CONSTRUCTOR_CONTRACT, vec![word], record),
    ].into_iter().map(|(implementation, contract, parameters, result)| {
        ScalarReference::RecordDirect {
            reference: DirectCall {
                impl_hash: implementation.into(), required_contract_hash: contract.into(),
            },
            signature: RecordCallSignature { parameters, result },
        }
    }).collect()
}

/// Generate the quotients used in the independent historical emission check.
fn quotient(power: u32) -> proc_macro2::TokenStream {
    if power == 0 {
        return quote!(value);
    }
    let divisor = syn::LitInt::new(&format!("{}u64", 10_u64.pow(power)), proc_macro2::Span::call_site());
    quote!((value / #divisor))
}

/// Match the original record definition, providers and complete nested call.
fn historical(file: &syn::File) -> Result<()> {
    let [construct, write, wrap, text, append, trap] = [CONSTRUCTOR, WRITER, WRAPPER, TEXT, EXTEND_ID, TRAP].map(native::source_symbol);
    let record = format_ident!("Record_{DIGITS}");
    historical_traversal(WRITE, &write, &file.items)?;
    historical_traversal(EXTEND, &append, &file.items)?;
    utf8_allocation(&file.items)?;
    require_item(&file.items, quote!(fn #trap() -> ! { std::process::abort() }))?;
    let owner = module(&file.items, "llmlang_record_owner_0")?;
    let fields = (0..20).rev().map(|power| {
        let name = format_ident!("digit_{power:02}");
        let digit = quotient(power);
        if power == 19 {
            quote!(#name: (#digit + 48u64) as u8)
        } else {
            let previous = quotient(power + 1);
            quote!(#name: (#digit - #previous * 10u64 + 48u64) as u8)
        }
    });
    let expected: [syn::ItemFn; 3] = [
        syn::parse_quote! { pub fn #construct(value: u64) -> #record { #record { #(#fields),* } } },
        syn::parse_quote! { pub fn #wrap(dst: &mut [u8], value: u64) -> Usize { #write(dst, #construct(value)) } },
        syn::parse_quote! {
            pub fn #text(value: u64) -> String {
                let mut buffer = [0u8; 20];
                let start = #wrap(&mut buffer, value);
                let digits = &buffer[start..];
                let mut owner: Allocation<u8> = llmlang_allocate_values_or_abort(<[_]>::len(&(digits)[..]));
                if !#append(&mut owner, &(digits)[..]) { #trap(); }
                match llmlang_allocation_into_utf8(owner) {
                    Ok(text) => text,
                    Err(_) => #trap(),
                }
            }
        },
    ];
    let reexports = &file.items;
    for reference in expected {
        let symbol = &reference.sig.ident;
        require_item(reexports, quote!(pub use llmlang_record_owner_0::#symbol;))?;
        let mut functions = owner.iter().filter_map(|item| match item {
            syn::Item::Fn(function) if function.sig.ident == *symbol => Some(function),
            _ => None,
        });
        let function = functions.next().ok_or_else(|| validation(format!("missing decimal function {symbol}")))?;
        if functions.next().is_some() || function.to_token_stream().to_string() != reference.to_token_stream().to_string() {
            return Err(validation(format!("changed historical decimal function {symbol}: {}", function.to_token_stream())));
        }
    }
    Ok(())
}

/// Use the unified spelling of the archived pointer-width result.
fn wrapper_body(mut signature: FunctionSignature, source: &str, calls: Vec<ScalarReference>) -> Result<AstEnvelope> {
    if signature.typed["result"] != "Usize" {
        return Err(validation("changed historical decimal result type"));
    }
    signature.typed["result"] = serde_json::json!("USize");
    let (_, body) = NamedFunctionText::from_decimal_write(source, &signature, calls).map_err(validation)?;
    Ok(body)
}

/// Derive the owned Text body with the archived writer, append and trap requirements.
fn text_body(signature: &FunctionSignature, source: &str, trap: PackageCall) -> Result<serde_json::Value> {
    let calls = [(WRAPPER, CONTRACT), (EXTEND_ID, EXTEND_CONTRACT)].map(|(implementation, contract)| DirectCall {
        impl_hash: implementation.into(),
        required_contract_hash: contract.into(),
    });
    let (_, projected) = NamedFunctionText::from_decimal_text(source, signature, calls, trap).map_err(validation)?;
    Ok(projected)
}

/// Resolve and compare the archived portable functions without changing their publication.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let program = shipped("stdlib", package)?;
    let state = super::tests::private_state_directory();
    let mut server = Server::open(state.path())?;
    for name in program.manifest.dependencies.keys() {
        let (dependency, id) = Server::load_snapshot(&Path::new(PACKAGES).join(name))?;
        server.state.snapshots.insert(id, dependency);
    }
    let builtin = server.state.snapshots.values().find(|dependency| dependency.name == "builtin")
        .ok_or_else(|| validation("missing historical decimal builtin dependency"))?;
    let trap = trap_reference(package, builtin)?;
    let linked = server.combined_package(&program)?;
    let bindings = server.native_catalogs(&program)?;
    let owners = server.native_owners(&program, &linked)?;
    let catalog = Server::native_catalog(&program)?;
    let mut exports = BTreeMap::new();
    for (name, id, provided) in [(CONSTRUCT, CONSTRUCTOR, CONSTRUCTOR_CONTRACT),
        (WRITE, WRITER, WRITER_CONTRACT), (WRAP, WRAPPER, CONTRACT),
        (DISPLAY, TEXT, CONTRACT), (EXTEND, EXTEND_ID, EXTEND_CONTRACT)] {
        let binding = &catalog[name];
        let (scope, selected) = binding.select(native::LINUX_X86_64, &package.tables["functions"])?;
        let row = &package.tables["functions"][id];
        let signature = package.function_signature(row).map_err(validation)?;
        if scope != ("", "") || selected != id || binding.pin.required_contract_hash != provided
            || row["provided_contract_hash"] != provided
            || changes::function_identity(&signature.typed, &row["canonical_body"], provided, scope)? != id
        {
            return Err(validation(format!("changed historical decimal binding {name}")));
        }
        changes::check_exact_function_contract(package, provided)?;
        exports.insert(name.to_owned(), id.to_owned());
    }
    if package.tables["structures"][DIGITS]["type_hash"] != DIGIT_TYPE {
        return Err(validation("changed historical decimal record type"));
    }
    for (id, operations) in [
        (TEXT, &["allocation::values", "allocation::into_utf8", "slice::len"][..]),
        (EXTEND_ID, &["allocation::capacity", "allocation::len", "allocation::push", "slice::len"]),
    ] {
        if !operations.iter().all(|name| {
            native::collection_operation_is_intrinsic(name, &package.manifest.language_version, &bindings.interfaces[id])
        }) {
            return Err(validation("changed historical decimal allocation intrinsic"));
        }
    }
    let native = native::lower("stdlib", &linked, &exports, &bindings, &owners, native::LINUX_X86_64,
        None, None, None)?;
    let stored: BTreeMap<_, _> = package.tables["verification_obligations"].iter().filter(|(_, row)| {
        row["kind"] == "call_compatibility" && exports.values().any(|id| row["caller_impl_hash"] == *id)
    }).map(|(id, row)| (id.clone(), row.clone())).collect();
    if native.executable || !native.imports.is_empty() || native.calls.len() != 6
        || !native.calls[CONSTRUCTOR].is_empty() || !native.calls[WRITER].is_empty()
        || native.calls[WRAPPER].len() != 2
        || native.calls[TEXT].len() != 3 || !native.calls[EXTEND_ID].is_empty()
        || stored.len() != 5 || obligations::rows(&linked, &native.calls)? != stored
    {
        return Err(validation("changed historical decimal call closure"));
    }
    historical(&syn::parse_file(&native.source).map_err(validation)?)?;

    // Reproduce with tests/stdlib_decimal_reference.py.
    [
        (CONSTRUCTOR, "aae3ffafa56baa2294aeba1acd30677e9b5d033cb33d5cfcf129e5e1cd4a808e"),
        (WRAPPER, "16339058fc3a644f71d27e3d99088a657fdfb55d8f9ad6ef7134d6671ab33827"),
        (TEXT, "0dbf06e18b98496a17262257c29a088f358bfa612752dc846e7dba46da6428cf"),
    ].into_iter().map(|(id, historical)| {
        let row = &package.tables["functions"][id];
        let signature = package.function_signature(row).map_err(validation)?;
        let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing historical decimal source"))?;
        let projected = match id {
            CONSTRUCTOR => serde_json::to_value(
                NamedFunctionText::from_record_constructor(source, &signature, DIGIT_TYPE.into()).map_err(validation)?.1,
            )?,
            WRAPPER => serde_json::to_value(wrapper_body(signature, source, references())?)?,
            TEXT => text_body(&signature, source, trap.clone())?,
            _ => return Err(validation("unexpected historical decimal function")),
        };
        Ok((id.to_owned(), (historical.to_owned(), body_hash(&projected).map_err(validation)?)))
    }).collect()
}

/// Reject changes to the constructor argument and distinguish the two exact call pins.
#[test]
fn shipped_decimal_composition_keeps_archived_record_and_call_order() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(PACKAGES).join("stdlib"))?.0.package();
    for (historical, active) in compare(&package)?.values() {
        assert_eq!(historical, active);
    }
    let row = &package.tables["functions"][WRAPPER];
    let signature = package.function_signature(row).map_err(validation)?;
    let original = row["canonical_body"].as_str().unwrap();
    let changed = original.replace("decimal_digits(value)", "decimal_digits(0u64)");
    assert_ne!(changed, original);
    assert!(wrapper_body(signature.clone(), &changed, references()).is_err());
    let mut swapped = references();
    swapped.swap(0, 1);
    assert!(wrapper_body(signature, original, swapped).is_err());

    let builtin = Server::load_snapshot(&Path::new(PACKAGES).join("builtin"))?.0;
    let trap = trap_reference(&package, &builtin)?;
    let row = &package.tables["functions"][TEXT];
    let signature = package.function_signature(row).map_err(validation)?;
    let original = row["canonical_body"].as_str().unwrap();
    for (before, after) in [
        ("[0u8; 20]", "[0u8; 19]"),
        ("&buffer[start..]", "&buffer[..start]"),
        ("allocation::into_utf8(owner)", "allocation::into_utf8(&owner)"),
    ] {
        let changed = original.replace(before, after);
        assert_ne!(original, changed);
        assert!(text_body(&signature, &changed, trap.clone()).is_err());
    }
    Ok(())
}
