//! Compare the archived signed diagnostic against its canonical source shape.

use super::{
    framing_projection::emitted,
    native, native_projection, obligations,
    stdio_entry_projection::load_dependencies,
    stdlib_projection::{allocation, module, require_item},
    validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{errno_framing, PackageCall},
    semantic_identity::{body_hash, interface_hash, SemanticFunction},
};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::Path, process::Command};
use syn::{parse_quote, File, ItemFn};

const OWNER: &str = "libc";
const NAME: &str = "libc.errno_message";
const IMPLEMENTATION: &str = "03e62404d54ea7b0815325c20941753665c0e69a2441ba521c67a6856c4f1d27";
const CONTRACT: &str = "26dd5509c35bd711c9a34574b7f6037ea07612b32dd3c02d9441e9207fb9d0a4";
const CALLEES: [&str; 5] = [
    "4719134cf3dc6a7625ab516ee7d6f9498906047cff3c9b78d33671aaab4d099a",
    "9d5c2d551c6ef2bc1c1114da27fab94e53e29b302d5250751727eff21a265f1d",
    "45e131cf8d505ee46648823a68726e9e23516321bc9dafb952566985965cfcb4",
    "b23280508fb94aa9e484831ecc5b76f51b1895066df417c0315121ff3dfb327b",
    "39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324",
];

/// Recover the emitted function and require exact agreement with the archived call obligations.
fn lower(package: &Package) -> Result<(native::Output, [PackageCall; 5])> {
    let program = native_projection::shipped(OWNER, package)?;
    let root = super::tests::private_state_directory();
    let mut server = Server::open(root.path())?;
    load_dependencies(&mut server)?;
    let target = native::LINUX_X86_64;
    let entry = Server::native_catalog(&program)?;
    let row = &program.tables["functions"][IMPLEMENTATION];
    let signature = package.function_signature(row).map_err(validation)?;
    if entry[NAME].select(target, &program.tables["functions"])? != (target, IMPLEMENTATION)
        || row["provided_contract_hash"] != CONTRACT
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
            != "(errno: AbiResult) -> ByteVec"
    {
        return Err(validation("changed archived signed diagnostic binding"));
    }
    let linked = server.validate(&program)?;
    let catalog = server.native_catalogs(&program)?;
    let output = native::lower(
        OWNER,
        &linked,
        &BTreeMap::from([(NAME.into(), IMPLEMENTATION.into())]),
        &catalog,
        &server.native_owners(&program, &linked)?,
        target,
        None,
        None,
        None,
    )?;
    let edges = &output.calls[IMPLEMENTATION];
    let stored = program.tables["verification_obligations"]
        .iter()
        .filter_map(|(key, item)| {
            (item["kind"] == "call_compatibility" && item["caller_impl_hash"] == IMPLEMENTATION)
                .then_some((key.clone(), item.clone()))
        })
        .collect();
    if edges.len() != CALLEES.len()
        || obligations::rows(
            &linked,
            &BTreeMap::from([(IMPLEMENTATION.into(), edges.clone())]),
        )? != stored
    {
        return Err(validation(
            "changed archived signed diagnostic call obligations",
        ));
    }
    let calls = errno_framing::INTERFACES
        .into_iter()
        .zip(CALLEES)
        .map(|(name, id)| {
            let binding = &catalog.interfaces[IMPLEMENTATION][name];
            if binding.select(target, &linked.tables["functions"])?.1 != id
                || !edges.iter().any(|edge| {
                    edge.callee_impl_hash == id
                        && edge.required_contract_hash == binding.pin.required_contract_hash
                        && edge
                            .binding
                            .as_ref()
                            .is_some_and(|bound| bound.interface == binding.pin)
                })
            {
                return Err(validation(format!(
                    "changed signed diagnostic call to {name}"
                )));
            }
            let signature = linked.tables["functions"][id]["function_signature_hash"]
                .as_str()
                .ok_or_else(|| validation("missing diagnostic provider signature"))?;
            Ok(PackageCall {
                package_slot: name
                    .split_once('.')
                    .expect("qualified diagnostic interface")
                    .0
                    .into(),
                qualified_interface: name.into(),
                required_interface_hash: interface_hash(
                    name,
                    &binding.pin.required_contract_hash,
                    signature,
                )
                .map_err(validation)?,
                required_contract_hash: binding.pin.required_contract_hash.clone(),
                function_signature_hash: signature.into(),
            })
        })
        .collect::<Result<Vec<_>>>()?
        .try_into()
        .map_err(|_| validation("missing diagnostic provider"))?;
    Ok((output, calls))
}

/// Independently check the entire emitted Rust function before projecting its meaning.
fn historical(file: &File, calls: &[PackageCall; 5]) -> Result<Value> {
    allocation(&file.items)?;
    let runtime = module(&file.items, "allocation")?;
    require_item(
        runtime,
        quote! {
            pub(super) fn llmlang_allocate_values_or_abort<T>(capacity: usize) -> Allocation<T> {
                Allocation { initialized: Vec::with_capacity(capacity), capacity }
            }
        },
    )?;
    require_item(
        runtime,
        quote! {
            pub(super) fn llmlang_allocation_into_values<T>(owner: Allocation<T>) -> Vec<T> {
                owner.initialized
            }
        },
    )?;
    let name = native::source_symbol(IMPLEMENTATION);
    let [magnitude, record, write, append, trap] = CALLEES.map(native::source_symbol);
    let expected: ItemFn = parse_quote! {
        pub fn #name(errno: AbiResult) -> Vec<u8> {
            let prefix = &b"Error: Kernel(Errno("[..];
            let suffix = &b"))\n"[..];
            let sign = if errno < 0 { &b"-"[..] } else { &b""[..] };
            let magnitude = #magnitude (errno as i64);
            let mut buffer = [0u8; 20];
            let start = #write (&mut buffer, #record (magnitude));
            let digits = &buffer[start..];
            let length = <[_]>::len(&(prefix)[..]) + <[_]>::len(&(sign)[..]) + <[_]>::len(&(digits)[..]) + <[_]>::len(&(suffix)[..]);
            let mut output: Allocation<u8> = llmlang_allocate_values_or_abort(length);
            if !#append (&mut output, &(prefix)[..]) { #trap(); }
            if !#append (&mut output, &(sign)[..]) { #trap(); }
            if !#append (&mut output, &(digits)[..]) { #trap(); }
            if !#append (&mut output, &(suffix)[..]) { #trap(); }
            llmlang_allocation_into_values(output)
        }
    };
    let actual = emitted(file, name)?.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed archived diagnostic lowering: {actual}"
        )));
    }
    let [abs, digits, trim, append, trap] = calls;
    Ok(json!({
        "encoding_version": 1,
        "body": {
            "kind": "errno_framing",
            "parameter": "AbiResult",
            "magnitude": {"input": 0, "as": "i64", "call": abs},
            "decimal_suffix": {"record": digits, "write": trim, "scratch_bytes": 20},
            "segments": [
                {"literal": [69, 114, 114, 111, 114, 58, 32, 75, 101, 114, 110, 101, 108, 40, 69, 114, 114, 110, 111, 40]},
                {"negative": [45], "otherwise": []},
                {"scratch_suffix": "decimal_suffix"},
                {"literal": [41, 41, 10]}
            ],
            "capacity": "sum_of_segment_lengths",
            "append": append,
            "on_append_failure": trap,
            "result": "move_allocation_values"
        }
    }))
}

/// Compare the preserved native lowering with the projected canonical source under the same pins.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (output, calls) = lower(package)?;
    let row = &package.tables["functions"][IMPLEMENTATION];
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing diagnostic body"))?;
    let candidate = errno_framing::project(source, &calls).map_err(validation)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let previous = historical(&file, &calls)?;
    Ok(BTreeMap::from([(
        IMPLEMENTATION.into(),
        (
            body_hash(&previous).map_err(validation)?,
            body_hash(&candidate).map_err(validation)?,
        ),
    )]))
}

/// Test branch and ownership mutations, the publication boundary, and native signed formatting.
#[test]
fn archived_signed_diagnostic_matches_canonical_body_and_bytes() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(native_projection::PACKAGES).join(OWNER))?
        .0
        .package();
    let (output, calls) = lower(&package)?;
    let row = &package.tables["functions"][IMPLEMENTATION];
    let source = row["canonical_body"]
        .as_str()
        .expect("archived diagnostic source");
    let candidate = errno_framing::project(source, &calls).map_err(validation)?;
    let historical = historical(
        &syn::parse_file(&output.source).map_err(validation)?,
        &calls,
    )?;
    assert_eq!(
        body_hash(&historical).map_err(validation)?,
        body_hash(&candidate).map_err(validation)?
    );
    for (before, after) in [
        ("errno < 0", "errno <= 0"),
        ("[0u8; 20]", "[0u8; 19]"),
        ("&buffer[start..]", "&buffer[..start]"),
        ("&mut output, sign", "&mut output, suffix"),
        (
            "allocation::into_values(output)",
            "allocation::into_values(buffer)",
        ),
    ] {
        let mutation = source.replace(before, after);
        assert_ne!(source, mutation, "{before}");
        assert!(
            errno_framing::project(&mutation, &calls).is_err(),
            "{before}"
        );
    }
    let mut wrong_order = calls.clone();
    wrong_order.swap(1, 2);
    assert!(errno_framing::project(source, &wrong_order).is_err());
    let canonical = llmlang_spg::canonical_ast::encode_body(&candidate).map_err(validation)?;
    assert_eq!(
        llmlang_spg::canonical_ast::decode_body(&canonical).map_err(validation)?,
        candidate
    );
    let candidate = SemanticFunction::new(
        row["function_signature_hash"].as_str().unwrap(),
        candidate,
        CONTRACT,
        "x86_64",
        "linux",
    )
    .map_err(validation)?;
    let refused = llmlang_spg::unified_record_proto_json(
        &package.manifest,
        "functions",
        &candidate.impl_hash,
        &candidate.to_row().map_err(validation)?,
    )
    .expect_err("diagnostic comparison must stay outside publication");
    assert!(
        refused
            .to_string()
            .contains("signed diagnostic framing is available only for comparison"),
        "{refused}"
    );

    let symbol = native::source_symbol(IMPLEMENTATION);
    let driver = quote! {
        fn main() {
            let boundaries = (0..19).flat_map(|power| {
                let decade = 10i64.pow(power);
                [decade - 1, decade, decade + 1, -decade + 1, -decade, -decade - 1]
            });
            for value in [i64::MIN, i64::MIN + 1, 0, i64::MAX - 1, i64::MAX]
                .into_iter().chain(boundaries).chain(-4095..=4095)
            {
                assert_eq!(archived::#symbol(value as _), format!("Error: Kernel(Errno({value}))\n").into_bytes());
            }
        }
    };
    let root = super::tests::private_state_directory();
    let source = root.path().join("errno-framing.rs");
    fs::write(
        &source,
        format!("mod archived {{\n{}\n}}\n{driver}", output.source),
    )?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let executable = root.path().join("errno-framing");
        let compiled = Command::new(&rustc)
            .args(["--edition=2021", "-C", optimization])
            .arg(&source)
            .arg("-o")
            .arg(&executable)
            .output()?;
        assert!(
            compiled.status.success(),
            "{optimization}: {}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let observed = Command::new(&executable).output()?;
        assert!(
            observed.status.success(),
            "{optimization}: {}",
            String::from_utf8_lossy(&observed.stderr)
        );
    }
    Ok(())
}
