//! U018 comparison of the archived pthread wrappers and their hosted runtime.

use super::{
    c_abi, changes, framing_projection::emitted, native, native_projection, obligations,
    stdio_entry_projection::load_dependencies, stdlib_projection::require_item, validation,
    Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        errno_access_archive::{LIBC_SNAPSHOT, LOCATION, TASK, THREAD},
        libc_pthread_archive::{
            Operation, CREATE, CREATE_SIGNATURE, HOST_THREAD_RUNTIME, JOIN, JOIN_SIGNATURE,
            PTHREAD_RUNTIME,
        },
        DirectCall,
    },
    semantic_identity::body_hash,
    CExport,
};
use quote::ToTokens;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, visit_mut::VisitMut, Block, Expr, File, Item, ItemFn, Lit, Meta};

const OWNER: &str = "libc";
const TARGET: native::Target<'_> = native::LINUX_X86_64;
const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const ENTRIES: [(&str, &str, &str, &str, Operation); 2] = [
    (
        "libc.pthread_create",
        CREATE,
        CREATE_SIGNATURE,
        "llmlang_c_pthread_create",
        Operation::Create,
    ),
    (
        "libc.pthread_join",
        JOIN,
        JOIN_SIGNATURE,
        "llmlang_c_pthread_join",
        Operation::Join,
    ),
];

fn lower(package: &Package) -> Result<(native::Output, String)> {
    let program = native_projection::shipped(OWNER, package)?;
    if super::snapshot_id(&program)? != LIBC_SNAPSHOT {
        return Err(validation("changed archived pthread package"));
    }
    let work = super::tests::private_state_directory();
    let mut server = Server::open(work.path())?;
    load_dependencies(&mut server)?;
    let linked = server.validate(&program)?;
    let selected = Server::native_catalog(&program)?;
    let root_specs = [
        (ENTRIES[0].0, CREATE, ENTRIES[0].3),
        (ENTRIES[1].0, JOIN, ENTRIES[1].3),
        ("libc.errno_location", LOCATION, "llmlang_c_errno_location"),
    ];
    let mut declarations = BTreeMap::new();
    let mut roots = BTreeMap::new();
    for (name, implementation, symbol) in root_specs {
        let binding = &selected[name];
        let raw = program
            .native_export(&binding.pin.interface_hash)
            .ok_or_else(|| validation("missing archived pthread-facing C declaration"))?;
        let declaration = CExport::from_value(&package.manifest, raw).map_err(validation)?;
        if binding.select(TARGET, &linked.tables["functions"])? != (TARGET, implementation)
            || declaration.symbol != symbol
        {
            return Err(validation("changed archived pthread-facing selection"));
        }
        declarations.insert(name.into(), declaration);
        roots.insert(name.into(), implementation.into());
    }
    let mut output = native::lower(
        OWNER,
        &linked,
        &roots,
        &server.native_catalogs(&program)?,
        &server.native_owners(&program, &linked)?,
        TARGET,
        None,
        None,
        None,
    )?;
    let mut expected = BTreeMap::from([(LOCATION, BTreeSet::from([TASK, THREAD]))]);
    for (_, implementation, signature, _, operation) in ENTRIES {
        let row = &package.tables["functions"][implementation];
        let typed = package.function_signature(row).map_err(validation)?.typed;
        if row["function_signature_hash"] != signature
            || row["provided_contract_hash"] != EMPTY
            || changes::function_identity(&typed, &row["canonical_body"], EMPTY, TARGET)?
                != implementation
        {
            return Err(validation("changed archived pthread wrapper identity"));
        }
        let direct = operation.dependencies();
        let edges = output
            .calls
            .get(implementation)
            .ok_or_else(|| validation("missing archived pthread caller in native output"))?;
        if edges.len() != direct.len()
            || !direct.iter().all(|required| {
                edges.iter().any(|edge| {
                    edge.binding.is_none()
                        && edge.callee_impl_hash == required.impl_hash
                        && edge.required_contract_hash == required.required_contract_hash
                })
            })
        {
            return Err(validation("changed archived pthread direct edge"));
        }
        expected.insert(
            implementation,
            edges
                .iter()
                .map(|edge| edge.callee_impl_hash.as_str())
                .collect(),
        );
        for edge in edges {
            expected.insert(edge.callee_impl_hash.as_str(), BTreeSet::new());
        }
    }
    let actual: BTreeMap<_, _> = output
        .calls
        .iter()
        .map(|(caller, edges)| {
            (
                caller.as_str(),
                edges
                    .iter()
                    .map(|edge| edge.callee_impl_hash.as_str())
                    .collect(),
            )
        })
        .collect();
    let archived_calls = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| {
            row["kind"] == "call_compatibility"
                && row["caller_impl_hash"]
                    .as_str()
                    .is_some_and(|caller| expected.contains_key(caller))
        })
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    let exports: BTreeMap<_, _> = roots
        .iter()
        .map(|(name, pin)| (name.as_str(), native::source_symbol(pin).to_string()))
        .collect();
    if output.executable
        || output.local_tasks
        || output.stackful
        || !output.imports.is_empty()
        || output.exports != serde_json::to_value(exports)?
        || actual != expected
        || obligations::rows(&linked, &output.calls)? != archived_calls
    {
        return Err(validation(
            "changed archived pthread runtime closure or stored obligations",
        ));
    }
    let header = c_abi::wrap(&linked, &roots, &declarations, &mut output)?;
    Ok((output, header))
}

fn check_runtime(file: &File) -> Result<()> {
    for (source, digest) in [
        (include_str!("native_pthread.rs"), PTHREAD_RUNTIME),
        (include_str!("native_host_thread.rs"), HOST_THREAD_RUNTIME),
    ] {
        if format!("{:x}", Sha256::digest(source.as_bytes())) != digest {
            return Err(validation("changed pinned hosted pthread runtime source"));
        }
        for item in syn::parse_file(source).map_err(validation)?.items {
            require_item(&file.items, item.to_token_stream())?;
        }
    }
    Ok(())
}

/// Restore only the emitted hosted operation and null predicate veneers.
struct RestoreThread<'a> {
    calls: &'a [DirectCall],
    arities: [usize; 2],
}

impl VisitMut for RestoreThread<'_> {
    fn visit_path_mut(&mut self, path: &mut syn::Path) {
        if path.leading_colon.is_none() {
            let text = path.to_token_stream().to_string();
            match text.as_str() {
                "__llmlang_pthread :: start_unregistered" => {
                    *path = parse_quote!(thread::start_unregistered)
                }
                "__llmlang_pthread :: register_started" => {
                    *path = parse_quote!(thread::register_started)
                }
                "__llmlang_pthread :: claim_registered" => {
                    *path = parse_quote!(thread::claim_registered)
                }
                "__llmlang_pthread :: wait_claimed" => *path = parse_quote!(thread::wait_claimed),
                "__llmlang_pthread :: JoinClaimError :: Missing" => {
                    *path = parse_quote!(JoinClaimError::Missing)
                }
                "__llmlang_pthread :: JoinClaimError :: SelfJoin" => {
                    *path = parse_quote!(JoinClaimError::SelfJoin)
                }
                _ => {}
            }
        }
    }

    fn visit_expr_mut(&mut self, expression: &mut Expr) {
        syn::visit_mut::visit_expr_mut(self, expression);
        if let Expr::Call(call) = expression {
            if let Expr::Path(path) = call.func.as_ref() {
                for (direct, arity) in self.calls.iter().zip(self.arities) {
                    if path
                        .path
                        .is_ident(&native::source_symbol(&direct.impl_hash))
                        && path.qself.is_none()
                        && path.attrs.is_empty()
                        && call.args.len() == arity
                        && call.attrs.is_empty()
                    {
                        let implementation = &direct.impl_hash;
                        let contract = &direct.required_contract_hash;
                        let args = &call.args;
                        *expression = parse_quote!(call(#implementation, #contract, #args));
                        return;
                    }
                }
            }
        }
        if let Expr::MethodCall(call) = expression {
            if call.method == "is_null"
                && call.args.is_empty()
                && call.attrs.is_empty()
                && call.turbofish.is_none()
            {
                if let Expr::Paren(receiver) = call.receiver.as_ref() {
                    let source = &receiver.expr;
                    *expression = parse_quote!(c_is_null(#source));
                }
            }
        }
    }
}

fn restored(item: &ItemFn, operation: Operation, direct: &[DirectCall]) -> Block {
    let arities = match operation {
        Operation::Create => [3, 2],
        Operation::Join => [1, 2],
    };
    let mut block = item.block.as_ref().clone();
    RestoreThread {
        calls: direct,
        arities,
    }
    .visit_block_mut(&mut block);
    block
}

fn check_veneer(file: &File, item: &ItemFn, operation: Operation, symbol: &str) -> Result<()> {
    let matching: Vec<_> =
        file.items
            .iter()
            .filter_map(|candidate| {
                match candidate {
        Item::Fn(function) if function.attrs.iter().any(|attr| {
            matches!(&attr.meta, Meta::NameValue(name) if name.path.is_ident("export_name")
                && matches!(&name.value, Expr::Lit(value)
                    if matches!(&value.lit, Lit::Str(literal) if literal.value() == symbol)))
        }) => Some(function),
        _ => None,
    }
            })
            .collect();
    let [actual] = matching.as_slice() else {
        return Err(validation(
            "missing or duplicated archived pthread C adapter",
        ));
    };
    let wrapper = &actual.sig.ident;
    let body = &item.sig.ident;
    let (signature, expected): (syn::Signature, ItemFn) = match operation {
        Operation::Create => (
            parse_quote!(unsafe fn #body(handle: *mut u64, attributes: *const core::ffi::c_void,
                entry: Option<unsafe extern "C" fn(*mut core::ffi::c_void) -> *mut core::ffi::c_void>,
                context: *mut core::ffi::c_void) -> I32),
            parse_quote! {
                #[export_name = #symbol]
                pub unsafe extern "C" fn #wrapper(arg_0: *mut u64, arg_1: *const core::ffi::c_void,
                    arg_2: Option<unsafe extern "C" fn(*mut core::ffi::c_void) -> *mut core::ffi::c_void>,
                    arg_3: *mut core::ffi::c_void) -> I32 {
                    unsafe { #body(arg_0, arg_1, arg_2, arg_3) }
                }
            },
        ),
        Operation::Join => (
            parse_quote!(unsafe fn #body(handle: u64, result: *mut *mut core::ffi::c_void) -> I32),
            parse_quote! {
                #[export_name = #symbol]
                pub unsafe extern "C" fn #wrapper(arg_0: u64, arg_1: *mut *mut core::ffi::c_void) -> I32 {
                    unsafe { #body(arg_0, arg_1) }
                }
            },
        ),
    };
    if item.sig.to_token_stream().to_string() != signature.to_token_stream().to_string()
        || !matches!(item.vis, syn::Visibility::Public(_))
        || item.attrs.len() != 1
        || item.attrs[0].to_token_stream().to_string()
            != quote::quote!(#[deny(unsafe_op_in_unsafe_fn)]).to_string()
        || actual.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(validation(
            "changed archived pthread native C adapter or provider prototype",
        ));
    }
    Ok(())
}

/// Check exact bodies, runtime definitions and C veneers independently of the closed AST encoding.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (output, _) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    check_runtime(&file)?;
    ENTRIES
        .into_iter()
        .map(|(_, implementation, signature, symbol, operation)| {
            let item = emitted(&file, native::source_symbol(implementation))?;
            check_veneer(&file, item, operation, symbol)?;
            let row = &package.tables["functions"][implementation];
            let source = row["canonical_body"]
                .as_str()
                .ok_or_else(|| validation("missing archived pthread source"))?;
            let direct = operation.dependencies();
            let named = operation.project(source, &direct).map_err(validation)?;
            let historical = restored(item, operation, &direct);
            let native = operation
                .project(&historical.to_token_stream().to_string(), &direct)
                .map_err(validation)?;
            if native != named {
                return Err(validation("archived pthread projections differ"));
            }
            super::libc_archive_comparison::require_archive_refusal(
                signature,
                &named,
                "archived pthread is available only for comparison",
            )?;
            let mutation = match operation {
                Operation::Create => {
                    source.replace("register_started(started)", "register_started(context)")
                }
                Operation::Join => source.replace("!c_is_null(result)", "true"),
            };
            if mutation == source || operation.project(&mutation, &direct).is_ok() {
                return Err(validation(
                    "archived pthread source accepted changed output behavior",
                ));
            }
            Ok((
                implementation.into(),
                (
                    body_hash(&native).map_err(validation)?,
                    body_hash(&named).map_err(validation)?,
                ),
            ))
        })
        .collect()
}

/// Build and exercise the actual archived C veneers with valid callback lifetimes.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_pthreads_preserve_the_hosted_callback_abi() -> Result<()> {
    use std::{fs, path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(native_projection::PACKAGES).join(OWNER))?
        .0
        .package();
    assert_eq!(compare(&package)?.len(), 2);
    let (output, header) = lower(&package)?;
    let directory = super::tests::private_state_directory();
    let work = directory.path();
    let source = work.join("pthread.c");
    let header_file = work.join("pthread_archive.h");
    fs::write(&header_file, header)?;
    let fixture = include_str!("../../build/server/tests/fixtures/libc_pthread_null_result.c");
    fs::write(
        &source,
        format!("#define main check_null_result\n{fixture}\n#undef main\n{C_CONTROLS}"),
    )?;
    for optimize in [false, true] {
        let level = if optimize { "O3" } else { "O0" };
        let library = work.join(format!("libpthread_{level}.so"));
        let executable = work.join(format!("pthread_{level}"));
        native::compile(&output, &library, TARGET, true, optimize, None)?;
        let c = Command::new("cc")
            .current_dir(work)
            .args(["-std=c17", "-Wall", "-Wextra", "-Werror", "-pthread"])
            .arg(format!("-{level}"))
            .arg("-include")
            .arg(&header_file)
            .arg(&source)
            .arg(&library)
            .arg("-o")
            .arg(&executable)
            .output()?;
        assert!(
            c.status.success(),
            "{level}: {}",
            String::from_utf8_lossy(&c.stderr)
        );
        let run = Command::new("timeout")
            .arg("15")
            .arg(&executable)
            .current_dir(work)
            .output()?;
        assert!(
            run.status.success(),
            "{level}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
    Ok(())
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const C_CONTROLS: &str = r#"
#include <pthread.h>
#include <stdatomic.h>
typedef void *(*Entry)(void *);
typedef int (*Create)(uint64_t *, const void *, Entry, void *);
typedef int (*Join)(uint64_t, void **);
static Create start = llmlang_c_pthread_create;
static Join join = llmlang_c_pthread_join;

static _Atomic uint64_t published;
static pthread_key_t key;
static void cleanup(void *p) {
    *(int *)p += 1;
}

static void *self_check(void *p) {
    uint64_t id;
    while (!(id = atomic_load_explicit(&published, memory_order_acquire))) {}
    void *untouched = p;
    assert(join(id, &untouched) == EDEADLK && untouched == p);
    assert(pthread_setspecific(key, p) == 0);
    atomic_store_explicit(&published, 0, memory_order_release);
    return p;
}

static void *return_context(void *context) {
    *(int *)context = 81;
    return context;
}

int main(void) {
    assert(check_null_result() == 0);
    int payload = 19;
    uint64_t token = UINT64_MAX;
    void *result = &token;
    assert(start(NULL, NULL, return_context, &payload) == EINVAL);
    assert(start(&token, NULL, NULL, &payload) == EINVAL);
    assert(start(&token, &payload, return_context, &payload) == ENOTSUP);
    assert(token == UINT64_MAX && payload == 19);
    assert(join(token, &result) == ESRCH && result == &token);
    assert(start(&token, NULL, return_context, &payload) == 0);
    assert(join(token, &result) == 0 && result == &payload && payload == 81);
    result = &token;
    assert(join(token, &result) == ESRCH && result == &token);
    assert(start(&token, NULL, return_context, &payload) == 0);
    assert(join(token, NULL) == 0);
    uint64_t stale = token;
    assert(pthread_key_create(&key, cleanup) == 0);
    assert(start(&token, NULL, self_check, &payload) == 0 && token > stale);
    assert(join(stale, &result) == ESRCH && result == &token);
    atomic_store_explicit(&published, token, memory_order_release);
    while (atomic_load_explicit(&published, memory_order_acquire)) {}
    assert(join(token, &result) == 0 && result == &payload && payload == 82);
    assert(pthread_key_delete(key) == 0);
    return 0;
}
"#;

#[test]
fn archived_pthread_protocol_rejects_changed_transfers_and_contracts() -> Result<()> {
    let package =
        Server::load_snapshot(&std::path::Path::new(native_projection::PACKAGES).join(OWNER))?
            .0
            .package();
    for (_, implementation, _, _, operation) in ENTRIES {
        let source = package.tables["functions"][implementation]["canonical_body"]
            .as_str()
            .unwrap();
        let direct = operation.dependencies();
        operation.project(source, &direct).map_err(validation)?;
        let mutations = match operation {
            Operation::Create => [
                ("callback, context", "callback, attributes"),
                ("callback, context", "other, context"),
                ("*handle = identifier", "*handle = 1"),
                ("return os_status", "return 0i32"),
                (
                    "register_started(started);",
                    "register_started(started); thread::register_started(started);",
                ),
            ],
            Operation::Join => [
                ("claim_registered(handle)", "claim_registered(1)"),
                ("wait_claimed(claim)", "wait_claimed(other)"),
                (
                    "let pointer =",
                    "thread::wait_claimed(claim); let pointer =",
                ),
                ("!c_is_null(result)", "true"),
                ("Err(_) => return 22i32", "Err(_) => return 0i32"),
            ],
        };
        for (from, to) in mutations {
            let altered = source.replace(from, to);
            assert_ne!(source, altered);
            assert!(operation.project(&altered, &direct).is_err());
        }
        for index in 0..2 {
            let mut altered = direct.clone();
            altered[index].required_contract_hash = EMPTY.into();
            assert!(operation.project(source, &altered).is_err());
            let mut reordered = direct.clone();
            reordered[index].impl_hash = direct[1 - index].impl_hash.clone();
            assert!(operation.project(source, &reordered).is_err());
        }
    }
    Ok(())
}
