//! U018 comparison of the native archived errno accessors and slot selector.

use super::{
    changes, framing_projection::emitted, native, native_projection, obligations,
    stdio_entry_projection::load_dependencies, validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        bootstrap_stdio::Provider,
        errno_access_archive::{
            Operation, BUILTIN_SNAPSHOT, GET, GET_CONTRACT, GET_SIGNATURE, LIBC_SNAPSHOT, LOCATION,
            LOCATION_CONTRACT, LOCATION_SIGNATURE, SET, SET_CONTRACT, SET_SIGNATURE, TASK, THREAD,
        },
    },
    semantic_identity::{body_hash, SemanticFunction},
};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{parse_quote, File, ItemFn};

const OWNER: &str = "libc";
const TARGET: native::Target<'_> = native::LINUX_X86_64;
const OPERATIONS: [(&str, &str, &str, &str, Operation); 3] = [
    (
        "libc.errno_location",
        LOCATION,
        LOCATION_SIGNATURE,
        LOCATION_CONTRACT,
        Operation::Location,
    ),
    (
        "libc.errno_get",
        GET,
        GET_SIGNATURE,
        GET_CONTRACT,
        Operation::Get,
    ),
    (
        "libc.errno_set",
        SET,
        SET_SIGNATURE,
        SET_CONTRACT,
        Operation::Set,
    ),
];

/// Lower the archived Rust roots without exporting a C ABI or loading any foreign library.
fn lower(package: &Package) -> Result<(native::Output, BTreeMap<&'static str, Vec<Provider>>)> {
    let program = native_projection::shipped(OWNER, package)?;
    if super::snapshot_id(&program)? != LIBC_SNAPSHOT {
        return Err(validation("changed archived libc snapshot"));
    }
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    load_dependencies(&mut server)?;
    let linked = server.validate(&program)?;
    let catalog = Server::native_catalog(&program)?;
    let bindings = server.native_catalogs(&program)?;
    let roots = BTreeMap::from([
        ("libc.archive_errno_location".into(), LOCATION.into()),
        ("libc.archive_errno_get".into(), GET.into()),
        ("libc.archive_errno_set".into(), SET.into()),
    ]);
    let output = native::lower(
        OWNER,
        &linked,
        &roots,
        &bindings,
        &server.native_owners(&program, &linked)?,
        TARGET,
        None,
        None,
        None,
    )?;
    if output.executable
        || !output.imports.is_empty()
        || output.calls.len() != OPERATIONS.len()
        || output.exports
            != json!({
                "libc.archive_errno_location": native::source_symbol(LOCATION).to_string(),
                "libc.archive_errno_get": native::source_symbol(GET).to_string(),
                "libc.archive_errno_set": native::source_symbol(SET).to_string()
            })
    {
        return Err(validation("changed archived errno access closure"));
    }

    let mut references = BTreeMap::new();
    for (name, caller, signature, contract, _) in OPERATIONS {
        let row = &package.tables["functions"][caller];
        let typed = package.function_signature(row).map_err(validation)?.typed;
        if catalog[name].select(TARGET, &linked.tables["functions"])? != (TARGET, caller)
            || row["function_signature_hash"] != signature
            || row["provided_contract_hash"] != contract
            || changes::function_identity(&typed, &row["canonical_body"], contract, TARGET)?
                != caller
        {
            return Err(validation("changed archived errno access binding"));
        }
        let edges = output
            .calls
            .get(caller)
            .ok_or_else(|| validation("missing archived errno access edge"))?;
        let archived = package.tables["verification_obligations"]
            .iter()
            .filter(|(_, row)| {
                row["kind"] == "call_compatibility" && row["caller_impl_hash"] == caller
            })
            .map(|(id, row)| (id.clone(), row.clone()))
            .collect();
        let expected: &[(&str, &str, &str)] = if caller == LOCATION {
            &[
                ("builtin.libc_task_errno_slot", TASK, BUILTIN_SNAPSHOT),
                ("builtin.libc_thread_errno_slot", THREAD, BUILTIN_SNAPSHOT),
            ]
        } else {
            &[("libc.errno_location", LOCATION, LIBC_SNAPSHOT)]
        };
        if edges.len() != expected.len()
            || obligations::rows(&linked, &BTreeMap::from([(caller.into(), edges.clone())]))?
                != archived
        {
            return Err(validation("changed archived errno access obligations"));
        }
        let mut providers = Vec::new();
        for &(name, pin, snapshot) in expected {
            let selected = &bindings.interfaces[caller][name];
            let provider = &linked.tables["functions"][pin];
            let edge = edges
                .iter()
                .find(|edge| edge.callee_impl_hash == pin)
                .ok_or_else(|| validation("wrong archived errno access provider"))?;
            let bound = edge
                .binding
                .as_ref()
                .ok_or_else(|| validation("missing archived errno access binding"))?;
            if selected.select(TARGET, &linked.tables["functions"])? != (TARGET, pin)
                || bound.interface != selected.pin
                || (bound.target_arch.as_str(), bound.target_os.as_str()) != TARGET
                || (bound.binding_arch.as_str(), bound.binding_os.as_str()) != TARGET
                || provider["provided_contract_hash"] != edge.required_contract_hash
                || provider["function_signature_hash"] != LOCATION_SIGNATURE
            {
                return Err(validation("changed archived errno access provider scope"));
            }
            providers.push(Provider {
                version_hash: bound.interface.version_hash.clone(),
                snapshot_id: snapshot.into(),
                qualified_interface: name.into(),
                interface_hash: bound.interface.interface_hash.clone(),
                required_contract_hash: edge.required_contract_hash.clone(),
                function_signature_hash: LOCATION_SIGNATURE.into(),
                implementation_hash: pin.into(),
            });
        }
        references.insert(caller, providers);
    }
    Ok((output, references))
}

/// Match each complete emitted Rust item, including the explicit unsafe block and pointer selection.
fn historical(item: &ItemFn, operation: Operation, providers: &[Provider]) -> Result<Value> {
    let [get, set, location] = [GET, SET, LOCATION].map(native::source_symbol);
    let expected: ItemFn = match operation {
        Operation::Location => parse_quote! {
            #[deny(unsafe_op_in_unsafe_fn)]
            pub unsafe fn #location() -> *mut I32 {
                unsafe {
                    let task = __llmlang_task_errno_slot();
                    let thread_slot = __llmlang_thread_errno_slot();
                    if (task).is_null() { thread_slot } else { task }
                }
            }
        },
        Operation::Get => parse_quote! {
            pub fn #get() -> I32 {
                unsafe { *#location() }
            }
        },
        Operation::Set => parse_quote! {
            pub fn #set(value: I32) -> () {
                unsafe { *#location() = value; }
            }
        },
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed emitted archived errno access: {}",
            item.to_token_stream()
        )));
    }
    operation.comparison_body(providers).map_err(validation)
}

fn check_runtime_spelling(file: &File) -> Result<()> {
    use super::stdlib_projection::require_item;
    require_item(
        &file.items,
        quote!(
            type I32 = i32;
        ),
    )?;
    require_item(
        &file.items,
        quote!(
            #[cfg(not(llmlang_shared_context))]
            fn __llmlang_task_errno() -> Option<*mut i32> {
                None
            }
        ),
    )
}

fn comparison_only(signature: &str, contract: &str, body: &Value) -> Result<()> {
    let mut changed = body.clone();
    changed["body"]["providers"][0]["implementation_hash"] = json!(SET);
    if body_hash(&changed).is_ok() {
        return Err(validation(
            "archived errno access accepted a substituted provider",
        ));
    }
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .map_err(validation)?;
    let function = SemanticFunction::new(signature, body.clone(), contract, TARGET.0, TARGET.1)
        .map_err(validation)?;
    let row = function.to_row().map_err(validation)?;
    let storage = llmlang_spg::unified_record_proto_json(
        &package.manifest,
        "functions",
        &function.impl_hash,
        &row,
    );
    package
        .tables
        .get_mut("functions")
        .expect("unified function table")
        .insert(function.impl_hash, row);
    for result in [
        storage.map(|_| ()),
        llmlang_spg::Graph::from_named_package(&package, Some(OWNER)).map(|_| ()),
        llmlang_spg::Graph::from_linked_package(&package, Some(OWNER)).map(|_| ()),
    ] {
        if !result.is_err_and(|error| {
            error
                .to_string()
                .contains("archived errno access is available only for comparison")
        }) {
            return Err(validation(
                "archived errno access reached storage or graph admission",
            ));
        }
    }
    Ok(())
}

/// Compare the exact source and emitted Rust for the archive rows.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (output, references) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    check_runtime_spelling(&file)?;
    OPERATIONS
        .into_iter()
        .map(|(_, implementation, signature, contract, operation)| {
            let providers = &references[implementation];
            let source = package.tables["functions"][implementation]["canonical_body"]
                .as_str()
                .expect("pinned archived errno source");
            let mutations: &[(&str, &str)] = match operation {
                Operation::Location => &[
                    ("c_is_null(task)", "c_is_null(thread_slot)"),
                    ("else { task }", "else { thread_slot }"),
                    ("libc_task_errno_slot", "libc_thread_errno_slot"),
                ],
                Operation::Get => &[
                    ("*libc::errno_location()", "0i32"),
                    (
                        "*libc::errno_location()",
                        "*builtin::libc_thread_errno_slot()",
                    ),
                    (
                        "*libc::errno_location()",
                        "{ *libc::errno_location() = 0; *libc::errno_location() }",
                    ),
                ],
                Operation::Set => &[
                    ("= value;", "= 0;"),
                    (
                        "*libc::errno_location()",
                        "*builtin::libc_thread_errno_slot()",
                    ),
                ],
            };
            for &(original, replacement) in mutations {
                let changed = source.replace(original, replacement);
                if changed == source || operation.project(&changed, providers).is_ok() {
                    return Err(validation(format!(
                        "archived errno access accepted a changed operation: {original}"
                    )));
                }
            }
            let named = operation.project(source, providers).map_err(validation)?;
            let native = historical(
                emitted(&file, native::source_symbol(implementation))?,
                operation,
                providers,
            )?;
            comparison_only(signature, contract, &named)?;
            if named != native {
                return Err(validation("changed archived errno access identity"));
            }
            Ok((
                implementation.to_owned(),
                (
                    body_hash(&native).map_err(validation)?,
                    body_hash(&named).map_err(validation)?,
                ),
            ))
        })
        .collect()
}

/// Run the exact emitted archive on its hosted thread and shared errno contexts.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_errno_access_preserves_task_choice_and_thread_isolation() -> Result<()> {
    use std::{fs, path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(native_projection::PACKAGES).join(OWNER))?
        .0
        .package();
    let (output, references) = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    check_runtime_spelling(&file)?;
    let [get, set, location] = [GET, SET, LOCATION].map(native::source_symbol);
    let selector = emitted(&file, location.clone())?;
    historical(selector, Operation::Location, &references[LOCATION])?;
    let getter = emitted(&file, get.clone())?;
    historical(getter, Operation::Get, &references[GET])?;
    historical(
        emitted(&file, set.clone())?,
        Operation::Set,
        &references[SET],
    )?;
    let mut changed = selector.clone();
    let original = changed.block.to_token_stream().to_string();
    let mutated = original.replace(
        &quote!(if (task).is_null()).to_string(),
        &quote!(if (thread_slot).is_null()).to_string(),
    );
    assert_ne!(mutated, original);
    changed.block = Box::new(syn::parse_str(&mutated).map_err(validation)?);
    assert!(historical(&changed, Operation::Location, &references[LOCATION]).is_err());
    let mut changed = getter.clone();
    changed.block = parse_quote!({ unsafe { *__llmlang_thread_errno_slot() } });
    assert!(historical(&changed, Operation::Get, &references[GET]).is_err());

    let driver = quote! {
        fn main() {
            let thread = unsafe { #location() };
            assert!(!thread.is_null());
            let address = thread as usize;
            for value in [i32::MIN, 0, 81, i32::MAX] {
                unsafe { thread.write(!value); }
                assert_eq!(#get(), !value);
                assert_eq!(unsafe { #location() }, thread);
                assert_eq!(unsafe { thread.read() }, !value);
                #set(value);
                assert_eq!(unsafe { thread.read() }, value);
                assert_eq!(#get(), value);
            }
            std::thread::spawn(move || {
                let worker = unsafe { #location() };
                assert!(!worker.is_null());
                assert_ne!(worker as usize, address);
                assert_eq!(#get(), 0);
                #set(77);
                assert_eq!(unsafe { worker.read() }, 77);
                assert_eq!(#get(), 77);
            }).join().unwrap();
            assert_eq!(unsafe { thread.read() }, i32::MAX);
            assert_eq!(#get(), i32::MAX);

            #[cfg(llmlang_shared_context)]
            {
                use witness_context::__llmlang_context_v1_swap_errno as swap;
                let mut first = 41i32;
                let mut second = 42i32;
                let first = core::ptr::addr_of_mut!(first);
                let second = core::ptr::addr_of_mut!(second);
                assert!(swap(first).is_null());
                assert_eq!(unsafe { #location() }, first);
                assert_eq!(#get(), 41);
                #set(-19);
                assert_eq!(unsafe { first.read() }, -19);
                assert_eq!(#get(), -19);
                assert_eq!(unsafe { thread.read() }, i32::MAX);
                assert_eq!(swap(second), first);
                assert_eq!(unsafe { #location() }, second);
                assert_eq!(#get(), 42);
                #set(91);
                assert_eq!(unsafe { first.read() }, -19);
                assert_eq!(unsafe { second.read() }, 91);
                assert_eq!(swap(core::ptr::null_mut()), second);
                assert_eq!(unsafe { #location() }, thread);
                assert_eq!(#get(), i32::MAX);
            }
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("errno_access.rs");
    let binary = directory.path().join("errno_access");
    let provider = include_str!("native_errno_provider.rs");
    fs::write(
        &source,
        format!(
            "{}\n#[cfg(llmlang_shared_context)] mod witness_context {{\n{provider}\n}}\n{driver}",
            output.source
        ),
    )?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for level in ["opt-level=0", "opt-level=3"] {
        for shared in [false, true] {
            let mut command = Command::new(&rustc);
            command
                .args(["--edition=2021", "-C", level])
                .arg(&source)
                .arg("-o")
                .arg(&binary);
            if shared {
                command.args(["--cfg", "llmlang_shared_context"]);
            }
            let compiled = command.output()?;
            assert!(
                compiled.status.success(),
                "{level}, shared={shared}: {}",
                String::from_utf8_lossy(&compiled.stderr)
            );
            let run = Command::new(&binary).output()?;
            assert!(
                run.status.success(),
                "{level}, shared={shared}: {}",
                String::from_utf8_lossy(&run.stderr)
            );
        }
    }
    Ok(())
}
