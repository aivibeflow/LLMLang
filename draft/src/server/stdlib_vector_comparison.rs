//! U018 comparison for the exact published generic vector providers.
use super::{
    bootstrap_path::{CONTRACT, EXTEND, PUSH, TO_VEC},
    changes, native, native_projection::{shipped, PACKAGES}, obligations,
    stdlib_projection::{allocation, module, require_item}, unified_source,
    validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{vector_extend_body, vector_push_body, PackageCall},
    named_function_text::NamedFunctionText,
    semantic_identity::{body_hash, interface_hash},
    FunctionSignature,
};
use quote::{quote, ToTokens};
use std::{collections::BTreeMap, path::Path};

pub(super) const TRAP: &str = "39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324";
const OPERATIONS: [(&str, &str, &str); 3] = [
    ("stdlib.to_vec", TO_VEC, "<T>(value: CloneSequence<T>) -> Vector<T>"),
    ("stdlib.extend_from_slice", EXTEND, "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit"),
    ("stdlib.push_value", PUSH, "<T>(output: MutVector<T>, value: T) -> Unit"),
];

/// Authenticate the historical portable trap before retaining its v2 requirement.
pub(super) fn trap_reference(package: &Package, provider: &super::Program) -> Result<PackageCall> {
    let catalog = Server::native_catalog(provider)?;
    let binding = catalog.get("builtin.trap").ok_or_else(|| validation("missing historical trap binding"))?;
    let (scope, impl_hash) = binding.select(native::LINUX_X86_64, &provider.tables["functions"])?;
    let row = &provider.tables["functions"][impl_hash];
    let signature = provider.package().function_signature(row).map_err(validation)?;
    if scope != ("", "") || impl_hash != TRAP || binding.pin.required_contract_hash != CONTRACT
        || row["provided_contract_hash"] != CONTRACT
        || package.manifest.dependencies.get("builtin") != provider.selection.binding_version.as_ref()
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != "() -> Never"
        || changes::function_identity(&signature.typed, &row["canonical_body"], CONTRACT, scope)? != TRAP
    {
        return Err(validation("changed historical vector clone trap"));
    }
    let signature = row["function_signature_hash"].as_str().ok_or_else(|| validation("missing trap signature"))?;
    Ok(PackageCall {
        package_slot: "builtin".into(), qualified_interface: "builtin.trap".into(),
        required_interface_hash: interface_hash("builtin.trap", CONTRACT, signature).map_err(validation)?,
        required_contract_hash: CONTRACT.into(), function_signature_hash: signature.into(),
    })
}

/// Read the complete historical emission before using the independent hashes.
fn historical(file: &syn::File) -> Result<()> {
    let items = &file.items;
    let [clone, append, push, trap] = [TO_VEC, EXTEND, PUSH, TRAP].map(native::source_symbol);
    allocation(items)?;
    require_item(items, quote!(fn #trap() -> ! { std::process::abort() }))?;
    let runtime = module(items, "allocation")?;
    require_item(runtime, quote! {
        pub(super) fn llmlang_allocate_values_or_abort<T>(capacity: usize) -> Allocation<T> {
            Allocation { initialized: Vec::with_capacity(capacity), capacity }
        }
    })?;
    require_item(runtime, quote! {
        pub(super) fn llmlang_allocation_into_values<T>(owner: Allocation<T>) -> Vec<T> {
            owner.initialized
        }
    })?;
    require_item(items, quote! {
        pub fn #clone<T: Clone>(value: &[T]) -> Vec<T> {
            let mut output = llmlang_allocate_values_or_abort(<[_]>::len(&(value)[..]));
            for element in value {
                if let Err(_) = llmlang_allocation_push(&mut output, core::clone::Clone::clone(element)) {
                    #trap();
                }
            }
            llmlang_allocation_into_values(output)
        }
    })?;
    require_item(items, quote! {
        pub fn #append<T: Clone>(output: &mut Vec<T>, source: &[T]) -> () {
            Vec::reserve(output, <[_]>::len(&(source)[..]));
            for element in source {
                Vec::push(output, core::clone::Clone::clone(element));
            }
        }
    })?;
    require_item(items, quote! {
        pub fn #push<T>(output: &mut Vec<T>, value: T) -> () {
            Vec::reserve(output, 1);
            Vec::push(output, value);
        }
    })
}

/// Project the exact named generic vector shapes with their resolved prototype.
fn candidate(id: &str, source: &str, signature: &FunctionSignature, trap: &PackageCall) -> Result<String> {
    let syntax: syn::Block = syn::parse_str(source).map_err(validation)?;
    let tokens = syntax.to_token_stream();
    let ast = match id {
        TO_VEC => NamedFunctionText::from_vector_clone(tokens, signature, trap.clone())
            .and_then(|text| text.vector_clone_body()).map_err(validation)?,
        EXTEND => {
            NamedFunctionText::from_vector_extend(tokens, signature).map_err(validation)?;
            vector_extend_body()
        }
        PUSH => {
            NamedFunctionText::from_vector_push(tokens, signature).map_err(validation)?;
            vector_push_body()
        }
        _ => return Err(validation("unexpected generic vector row")),
    };
    body_hash(&ast).map_err(validation)
}

/// Resolve and compare the three providers under their archived contracts.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let program = shipped("stdlib", package)?;
    let dir = super::tests::private_state_directory();
    let mut server = Server::open(dir.path())?;
    for name in program.manifest.dependencies.keys() {
        let (dependency, id) = Server::load_snapshot(&Path::new(PACKAGES).join(name))?;
        server.state.snapshots.insert(id, dependency);
    }
    let provider = server.state.snapshots.values().find(|program| program.name == "builtin")
        .ok_or_else(|| validation("missing published builtin provider"))?;
    let trap = trap_reference(package, provider)?;
    let linked = server.combined_package(&program)?;
    let bindings = server.native_catalogs(&program)?;
    let owners = server.native_owners(&program, &linked)?;
    let catalog = Server::native_catalog(&program)?;
    let mut exports = BTreeMap::new();
    for (name, id, expected) in OPERATIONS {
        let binding = &catalog[name];
        let (scope, selected) = binding.select(native::LINUX_X86_64, &package.tables["functions"])?;
        let row = &package.tables["functions"][id];
        let signature = package.function_signature(row).map_err(validation)?;
        let contract = &binding.pin.required_contract_hash;
        let visible = &bindings.interfaces[id];
        let version = &package.manifest.language_version;
        let exact_intrinsics = match id {
            TO_VEC => unified_source::vector_clone_intrinsics(version, visible),
            EXTEND => unified_source::vector_extend_intrinsics(version, visible),
            _ => unified_source::vector_push_intrinsics(version, visible),
        };
        if scope != ("", "") || selected != id || row["provided_contract_hash"] != *contract
            || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != expected
            || changes::function_identity(&signature.typed, &row["canonical_body"], contract, scope)? != id
            || !exact_intrinsics
        {
            return Err(validation(format!("changed historical vector binding {name}")));
        }
        if id == PUSH {
            unified_source::check_vector_push_contract(package, contract, &signature.typed)?;
        } else {
            unified_source::check_vector_contract(package, contract, &signature.typed, id == TO_VEC)?;
        }
        exports.insert(name.to_owned(), id.to_owned());
    }
    let output = native::lower("stdlib", &linked, &exports, &bindings, &owners, native::LINUX_X86_64,
        None, None, None)?;
    let stored = package.tables["verification_obligations"].iter().filter(|(_, row)| {
        row["kind"] == "call_compatibility" && exports.values().any(|id| row["caller_impl_hash"] == *id)
    }).map(|(key, row)| (key.clone(), row.clone())).collect();
    if output.executable || !output.imports.is_empty()
        || output.calls.len() != 4 || output.calls.values().map(|calls| calls.len()).sum::<usize>() != 1
        || !output.calls[TO_VEC].iter().any(|call| call.callee_impl_hash == TRAP && call.required_contract_hash == CONTRACT)
        || obligations::rows(&linked, &output.calls)? != stored
    {
        return Err(validation("changed historical vector runtime closure"));
    }
    historical(&syn::parse_file(&output.source).map_err(validation)?)?;
    // Reproduce with tests/stdlib_vector_reference.py.
    [
        (TO_VEC, "8f7f4de5f55360562b9a3ccbaa10895008a6e3a797f8cf593dac21f381edcbcd"),
        (EXTEND, "c230c71d4fba914975b5acb4bb26846fbc57a3fa3356454c62d49796bf7851fb"),
        (PUSH, "0dbb85e3735d0138fc4f8d1915057156418a8804971949c94dd471a09f9da6f7"),
    ].into_iter().map(|(id, expected)| {
        let row = &package.tables["functions"][id];
        let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing historical vector source"))?;
        let signature = package.function_signature(row).map_err(validation)?;
        Ok((id.to_owned(), (expected.into(), candidate(id, source, &signature, &trap)?)))
    }).collect()
}

/// Distinguish the reserved capacity, ordered clone and by-value push.
#[test]
fn shipped_generic_vector_providers_keep_moves_borrows_and_trap() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(PACKAGES).join("stdlib"))?.0.package();
    for (historical, active) in compare(&package)?.values() {
        assert_eq!(historical, active);
    }
    let provider = Server::load_snapshot(&Path::new(PACKAGES).join("builtin"))?.0;
    let trap = trap_reference(&package, &provider)?;
    for (id, from, to) in [
        (TO_VEC, "builtin::trap()", "builtin::trap(value)"),
        (EXTEND, "slice::len(source)", "1"),
        (PUSH, "vector::push(output, value)", "vector::push(output, value::clone(value))"),
    ] {
        let row = &package.tables["functions"][id];
        let signature = package.function_signature(row).map_err(validation)?;
        let source = row["canonical_body"].as_str().unwrap();
        let changed = source.replace(from, to);
        assert_ne!(changed, source);
        assert!(candidate(id, &changed, &signature, &trap).is_err());
    }
    Ok(())
}
