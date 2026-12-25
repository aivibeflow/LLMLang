//! Runs the actual exact record emitter with already admitted ordinary cleanup pins.

use super::admit;
use crate::{native, native_record};
use llmlang_spg::structure::Declaration;
use llmlang_spg::structure_layout::{exact_declaration_row, ExactLayout, TargetAbiProfile};
use llmlang_spg::{Graph, Manifest, Package, EXACT_LAYOUTS_LANGUAGE_VERSION, LINUX_X86_64_C_ABI};
use proc_macro2::TokenStream;
use quote::quote;
use serde_json::{json, Value};
use std::{collections::BTreeMap, ffi::OsString, fs, process::Command};
use syn::{Block, Ident};

const VERSION: &str = "cleanup-order-version";
const CONTRACT: &str = "cleanup-order-contract";

fn insert(package: &mut Package, table: &str, key: &str, row: Value) {
    package.tables.get_mut(table).unwrap().insert(key.into(), row);
}

struct Record {
    declaration: Declaration,
    layout: ExactLayout,
    pin: String,
}

fn record(
    package: &mut Package,
    abi: &TargetAbiProfile,
    declaration: Value,
    nested: &[(&str, &Record)],
) -> Record {
    let declaration = serde_json::from_value(declaration).unwrap();
    let row = exact_declaration_row(&declaration, |pin| {
        Ok(package.tables["structures"][pin]["identity_hash"].as_str().unwrap().into())
    }).unwrap();
    let declaration_hash = row["struct_impl_hash"].as_str().unwrap().to_owned();
    let fields = nested.iter().map(|(member, record)| {
        (member.to_string(), json!({"layout_hash": record.layout.layout_hash()}))
    }).collect::<serde_json::Map<String, Value>>();
    let layout = ExactLayout::derive_record(
        &declaration_hash, &declaration, abi.clone(),
        serde_json::from_value(json!(fields)).unwrap(),
        |hash| nested.iter().map(|(_, record)| &record.layout)
            .find(|layout| layout.layout_hash() == hash),
    ).unwrap();
    let pin = layout.type_hash().unwrap();
    insert(package, "structures", &declaration_hash, row);
    insert(package, "structure_layouts", layout.layout_hash(), json!(layout));
    insert(package, "structure_types", &pin, json!({
        "type_hash": pin, "layout_hash": layout.layout_hash(),
    }));
    Record { declaration, layout, pin }
}

fn bind(
    package: &mut Package,
    abi: &TargetAbiProfile,
    record: &Record,
    body: &str,
) -> String {
    let name = &record.declaration.name;
    let interface = format!("{name}.dispose");
    let implementation = format!("{}_dispose", name.replace('.', "_"));
    let signature = package.stage_function_signature(&json!({
        "parameters": [{"name": "value", "type": {
            "borrow": "exclusive", "type": {"type_hash": record.pin},
        }}],
        "result": "Unit",
    })).unwrap();
    insert(package, "structure_bindings", &abi.binding_key(VERSION, name).unwrap(), json!({
        "version_hash": VERSION, "structure_name": name, "target_abi_profile": abi, "type_hash": record.pin,
    }));
    insert(package, "interfaces", &interface, json!({
        "name": interface, "public_contract_hash": CONTRACT,
    }));
    insert(package, "bindings", &interface, json!({
        "version_hash": VERSION, "interface_hash": interface, "impl_hash": implementation,
        "arch": "x86_64", "os": "linux",
    }));
    insert(package, "functions", &implementation, json!({
        "arch": "x86_64", "os": "linux", "canonical_body": body,
        "provided_contract_hash": CONTRACT, "function_signature_hash": signature,
    }));
    implementation
}

fn run_exact_ordinary_cleanup(scenario: impl FnOnce(&[Ident]) -> TokenStream) {
    let mut package = Package::empty(Manifest {
        language_version: EXACT_LAYOUTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: BTreeMap::new(),
    });
    let abi = TargetAbiProfile { abi: LINUX_X86_64_C_ABI.into(), version: 1 };
    let leaf = record(&mut package, &abi, json!({
        "name": "example.Leaf", "parents": [], "copy_policy": "forbidden", "cleanup": "dispose",
        "fields": [{"name": "tag", "type": "U16"}],
    }), &[]);
    let branch = record(&mut package, &abi, json!({
        "name": "example.Branch", "parents": [], "copy_policy": "forbidden", "cleanup": "dispose",
        "fields": [
            {"name": "early", "type": {"struct_impl_hash": leaf.layout.declaration_hash()}},
            {"name": "tail", "type": "U16"},
        ],
    }), &[("early", &leaf)]);
    let owner = record(&mut package, &abi, json!({
        "name": "example.Owner", "copy_policy": "forbidden", "cleanup": "dispose",
        "parents": [
            {"name": "z_parent", "struct_impl_hash": leaf.layout.declaration_hash()},
            {"name": "a_branch", "struct_impl_hash": branch.layout.declaration_hash()},
        ],
        "fields": [
            {"name": "z_field", "type": {"struct_impl_hash": leaf.layout.declaration_hash()}},
            {"name": "a_field", "type": {"struct_impl_hash": leaf.layout.declaration_hash()}},
        ],
    }), &[("z_parent", &leaf), ("a_branch", &branch), ("z_field", &leaf), ("a_field", &leaf)]);

    // Resolve the authentic layout/type rows with the same graph as the exact
    // emitter. The version-scoped prospective binding catalog is test-only.
    let mut reachable = native_record::Reachable::default();
    reachable.add_exact_signature(&json!({"type_hash": owner.pin}), &owner.declaration.name);
    let refusal = native_record::emit(&package, reachable, Vec::new(), &BTreeMap::new()).unwrap_err();
    assert!(refusal.message.contains("require layout-aware lowering"));
    let graph = Graph::from_package(&package).unwrap();
    graph.check_exact_type_layouts([(&*owner.pin, owner.declaration.name.clone())]).unwrap();
    insert(&mut package, "versions", VERSION, json!({"version_hash": VERSION, "version": "1"}));
    insert(&mut package, "contracts", CONTRACT, json!({"contract_kind": "function"}));
    let records = [&leaf, &branch, &owner];
    let bodies = ["{ remember(value.tag); }", "{ remember(8); }", "{ remember(9); }"];
    let owners = records.iter().zip(bodies).map(|(record, body)| {
        (bind(&mut package, &abi, record, body), Some("example".to_owned()))
    }).collect();
    let mut definitions = Vec::new();
    let mut names = Vec::<Ident>::new();
    for record in records {
        let implementation = admit(
            &package, &owners, VERSION, &record.declaration.name, &record.pin, native::LINUX_X86_64,
        ).unwrap();
        let cleanup = native::source_symbol(&implementation);
        let row = &package.tables["functions"][&implementation];
        let body: Block = syn::parse_str(row["canonical_body"].as_str().unwrap()).unwrap();
        let (_, layout) = graph.exact_structure_type(&record.pin).unwrap();
        let (name, definition) = native_record::exact_record_definition(
            &record.declaration, layout, &graph, &mut Vec::new(), Some(&cleanup),
        ).unwrap();
        definitions.push(quote! {
            #definition
            fn #cleanup(value: &mut #name) #body
        });
        names.push(name);
    }

    let scenario = scenario(&names);
    let source = quote! {
        #(#definitions)*
        static TRACE: std::sync::Mutex<Vec<u16>> = std::sync::Mutex::new(Vec::new());
        fn remember(tag: u16) {
            TRACE.lock().unwrap().push(tag);
        }
        fn main() {
            #scenario
        }
    };
    run_emitted(source);
}

fn run_emitted(source: TokenStream) {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("ordinary_cleanup.rs");
    let executable = directory.path().join("ordinary_cleanup");
    fs::write(&input, source.to_string()).unwrap();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
    for optimization in ["opt-level=0", "opt-level=3"] {
        let compiled = Command::new(&rustc)
            .args(["--edition=2021", "-C", "panic=abort", "-C", optimization])
            .arg(&input).arg("-o").arg(&executable).output().unwrap();
        assert!(compiled.status.success(), "{optimization}: {}", String::from_utf8_lossy(&compiled.stderr));
        let run = Command::new(&executable).output().unwrap();
        assert!(run.status.success(), "{optimization}: {}", String::from_utf8_lossy(&run.stderr));
    }
}

#[test]
fn emits_exact_ordinary_cleanup_order_for_complete_owner() {
    run_exact_ordinary_cleanup(|names| {
        let [leaf, branch, owner] = names else { unreachable!() };
        quote! {
            let owner = #owner::__llmlang_try_new::<&str>(
                || Ok(#leaf::__llmlang_new(1)),
                || Ok(#branch::__llmlang_new(#leaf::__llmlang_new(2), 0)),
                || Ok(#leaf::__llmlang_new(3)),
                || Ok(#leaf::__llmlang_new(4)),
            ).unwrap();
            let moved = owner;
            assert!(TRACE.lock().unwrap().is_empty());
            drop(moved);
            assert_eq!(*TRACE.lock().unwrap(), [9, 4, 3, 8, 2, 1]);
        }
    });
}

#[test]
fn emits_exact_ordinary_cleanup_order_for_partial_owner() {
    run_exact_ordinary_cleanup(|names| {
        let [leaf, branch, owner] = names else { unreachable!() };
        quote! {
            let nested_failure = #owner::__llmlang_try_new(
                || { remember(10); Ok(#leaf::__llmlang_new(1)) },
                || #branch::__llmlang_try_new(
                    || { remember(20); Ok(#leaf::__llmlang_new(2)) },
                    || { remember(21); Err("parent tail") },
                ),
                || panic!("first own field must stay uninitialized"),
                || panic!("second own field must stay uninitialized"),
            );
            assert!(matches!(nested_failure, Err("parent tail")));
            assert_eq!(std::mem::take(&mut *TRACE.lock().unwrap()), [10, 20, 21, 2, 1]);

            let field_failure = #owner::__llmlang_try_new(
                || Ok(#leaf::__llmlang_new(1)),
                || Ok(#branch::__llmlang_new(#leaf::__llmlang_new(2), 0)),
                || Ok(#leaf::__llmlang_new(3)),
                || Err("final own field"),
            );
            assert!(matches!(field_failure, Err("final own field")));
            assert_eq!(*TRACE.lock().unwrap(), [3, 8, 2, 1]);
        }
    });
}

// Exercise the production Drop implementation of the current unified edition.
// The instrumented operations stand in for bodies after provider selection.
#[test]
fn unified_ordinary_cleanup_runs_owner_then_declaration_order() {
    let mut package = Package::empty(Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: BTreeMap::new(),
    }).as_unified_profile().unwrap();
    let abi = TargetAbiProfile { abi: LINUX_X86_64_C_ABI.into(), version: 1 };
    let leaf = record(&mut package, &abi, json!({
        "name": "example.Leaf", "parents": [], "copy_policy": "forbidden", "cleanup": "dispose",
        "fields": [{"name":"tag","type":"U16"}],
    }), &[]);
    let leaf_hash = leaf.layout.declaration_hash();
    let owner = record(&mut package, &abi, json!({
        "name": "example.Owner", "copy_policy": "forbidden", "cleanup": "finish",
        "parents": [{"name":"base","struct_impl_hash":leaf_hash}],
        "fields": [
            {"name":"z","type":{"struct_impl_hash":leaf_hash}},
            {"name":"a","type":{"struct_impl_hash":leaf_hash}},
        ],
    }), &[("base",&leaf),("z",&leaf),("a",&leaf)]);
    let owner_hash = owner.layout.declaration_hash();
    let layouts = BTreeMap::from([
        (leaf_hash.to_owned(), leaf.layout.clone()),
        (owner_hash.to_owned(), owner.layout.clone()),
    ]);
    let emit = |pins: &BTreeMap<String, String>| {
        let mut reached = native_record::Reachable::default();
        reached.add_signature(&json!({"struct_impl_hash":owner_hash}));
        reached.add_foreign_layouts(&layouts).unwrap();
        native_record::emit(&package, reached, Vec::new(), pins)
    };
    let mut pins = BTreeMap::from([(owner_hash.to_owned(), "aa".repeat(32))]);
    assert!(emit(&pins).unwrap_err().message.contains(leaf_hash));
    pins.insert(leaf_hash.to_owned(), "bb".repeat(32));
    let definitions: TokenStream = emit(&pins).unwrap().0.parse().unwrap();
    let finish = native::source_symbol(&pins[owner_hash]);
    let dispose = native::source_symbol(&pins[leaf_hash]);
    let leaf = native_record::symbol(leaf_hash);
    let owner = native_record::symbol(owner_hash);
    run_emitted(quote! {
        #definitions
        static TRACE: std::sync::Mutex<Vec<u16>> = std::sync::Mutex::new(Vec::new());
        fn #finish(_: &mut #owner) { TRACE.lock().unwrap().push(9); }
        fn #dispose(value: &mut #leaf) { TRACE.lock().unwrap().push(value.tag); }
        fn attempt(stop: u16) -> Result<(), u16> {
            let make = |tag| if stop == tag { Err(tag) } else { Ok(#leaf {tag}) };
            let owner = #owner {base:make(1)?, z:make(2)?, a:make(3)?};
            let _moved = owner;
            if stop == 4 { return Err(4); }
            Ok(())
        }
        fn main() {
            for (stop, expected) in [(0,vec![9,1,2,3]),(1,vec![]),(2,vec![1]),
                                     (3,vec![2,1]),(4,vec![9,1,2,3])] {
                assert_eq!(attempt(stop).err(), (stop != 0).then_some(stop));
                assert_eq!(std::mem::take(&mut *TRACE.lock().unwrap()), expected);
            }
        }
    });
}
