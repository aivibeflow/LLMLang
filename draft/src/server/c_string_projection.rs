//! Compare the archived C-string conversion with its named, comparison-only form.

use super::{
    framing_projection::emitted,
    native, obligations,
    stdio_entry_projection::{load_dependencies, STDLIB},
    stdlib_projection::{allocation, require_item},
    validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{PackageCall, AST_ENCODING_VERSION},
    named_function_text::NamedFunctionText,
    semantic_identity::{body_hash, interface_hash, SemanticFunction},
};
use quote::{quote, ToTokens};
use serde_json::json;
use std::{collections::BTreeMap, fs, process::Command};
use syn::{parse_quote, File, ItemFn};

const NAME: &str = "stdlib.cstring_from_bytes";
pub(super) const IMPLEMENTATION: &str =
    "b4199476d83affc7e4b6f99a177496bdb6113947095c888f1331a40bfc42bcba";
const CALLEES: [(&str, &str, &str); 3] = [
    (
        "stdlib",
        "stdlib.first_byte",
        "92393a1195a5c28ed2637f49e08fa837a85508c86706fd42ac58521af22d1e4a",
    ),
    (
        "stdlib",
        "stdlib.append_bytes",
        "b23280508fb94aa9e484831ecc5b76f51b1895066df417c0315121ff3dfb327b",
    ),
    (
        "builtin",
        "builtin.trap",
        "39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324",
    ),
];

/// Resolve the archived implementation and verify its exact linked call obligations.
fn lower(package: &Package) -> Result<(native::Output, [PackageCall; 3])> {
    let root = super::tests::private_state_directory();
    let mut server = Server::open(root.path())?;
    load_dependencies(&mut server)?;
    let program = &server.state.snapshots[STDLIB];
    if program.manifest != package.manifest || program.tables != package.tables {
        return Err(validation("expected the exact shipped C-string provider"));
    }
    let target = native::LINUX_X86_64;
    let local = Server::native_catalog(program)?;
    if local[NAME].select(target, &package.tables["functions"])? != (("", ""), IMPLEMENTATION) {
        return Err(validation("changed archived C-string binding"));
    }
    let linked = server.validate(program)?;
    let catalog = server.native_catalogs(program)?;
    let output = native::lower(
        "stdlib",
        &linked,
        &BTreeMap::from([(NAME.into(), IMPLEMENTATION.into())]),
        &catalog,
        &server.native_owners(program, &linked)?,
        target,
        None,
        None,
        None,
    )?;
    let direct = output
        .calls
        .get(IMPLEMENTATION)
        .ok_or_else(|| validation("missing archived C-string calls"))?;
    let archived = package.tables["verification_obligations"]
        .iter()
        .filter_map(|(key, row)| {
            (row["kind"] == "call_compatibility" && row["caller_impl_hash"] == IMPLEMENTATION)
                .then_some((key.clone(), row.clone()))
        })
        .collect();
    if direct.len() != CALLEES.len()
        || obligations::rows(
            &linked,
            &BTreeMap::from([(IMPLEMENTATION.into(), direct.clone())]),
        )? != archived
    {
        return Err(validation("changed archived C-string call obligations"));
    }
    let mut calls = Vec::new();
    for (slot, name, implementation) in CALLEES {
        let binding = &catalog.interfaces[IMPLEMENTATION][name];
        if binding.select(target, &linked.tables["functions"])?.1 != implementation
            || !direct.iter().any(|edge| {
                edge.callee_impl_hash == implementation
                    && edge.required_contract_hash == binding.pin.required_contract_hash
                    && edge
                        .binding
                        .as_ref()
                        .is_some_and(|bound| bound.interface == binding.pin)
            })
        {
            return Err(validation(format!("changed C-string call to {name}")));
        }
        let function = &linked.tables["functions"][implementation];
        let signature = function["function_signature_hash"]
            .as_str()
            .ok_or_else(|| validation("missing historical C-string helper prototype"))?;
        calls.push(PackageCall {
            package_slot: slot.into(),
            qualified_interface: name.into(),
            required_interface_hash: interface_hash(
                name,
                &binding.pin.required_contract_hash,
                signature,
            )
            .map_err(validation)?,
            required_contract_hash: binding.pin.required_contract_hash.clone(),
            function_signature_hash: signature.into(),
        });
    }
    let calls = calls
        .try_into()
        .map_err(|_| validation("missing C-string reference"))?;
    check_proof_inputs(&linked, &catalog.interfaces[IMPLEMENTATION], &calls)?;
    Ok((output, calls))
}

/// Require the same query and callee proof keys before carrying the archived evidence forward.
fn check_proof_inputs(
    package: &Package,
    catalog: &native::Catalog,
    calls: &[PackageCall; 3],
) -> Result<()> {
    let row = &package.tables["functions"][IMPLEMENTATION];
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing C-string source"))?;
    let mut rules = package.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == row["provided_contract_hash"]);
    let rule = rules
        .next()
        .ok_or_else(|| validation("missing C-string body contract"))?;
    if rules.next().is_some() {
        return Err(validation("ambiguous C-string body contract"));
    }
    let (_, ast) =
        NamedFunctionText::from_c_string(source, &signature, calls.clone()).map_err(validation)?;
    let legacy = super::c_string_proof::query(package, &signature.typed, rule, source, catalog)?;
    let canonical = super::c_string_proof::comparison_query(package, &ast, catalog)?;
    if canonical != legacy {
        return Err(validation(
            "C-string comparison changed the query or required provider proofs",
        ));
    }
    let mut shifted = calls.clone();
    let append = &mut shifted[1];
    append.required_contract_hash = "ff".repeat(32);
    append.required_interface_hash = interface_hash(
        &append.qualified_interface,
        &append.required_contract_hash,
        &append.function_signature_hash,
    )
    .map_err(validation)?;
    let (_, altered) =
        NamedFunctionText::from_c_string(source, &signature, shifted).map_err(validation)?;
    let refused = super::c_string_proof::comparison_query(package, &altered, catalog)
        .expect_err("a rehashed provider contract must change the selected proof context");
    assert!(
        refused
            .message
            .contains("different provider prototype or contract"),
        "{refused}"
    );
    Ok(())
}

/// Check the complete emitted operation and its two Rust C-string helpers.
fn historical(file: &File, calls: &[PackageCall; 3]) -> Result<serde_json::Value> {
    allocation(&file.items)?;
    let symbol = native::source_symbol(IMPLEMENTATION);
    let [first, append, trap] = CALLEES.map(|(_, _, id)| native::source_symbol(id));
    let expected: ItemFn = parse_quote! {
        pub fn #symbol(input: &[u8]) -> std::result::Result<CString, std::ffi::NulError> {
            let mut buffer: Allocation<u8> = llmlang_allocate_values_or_abort(<[_]>::len(&(input)[..]) + 1);
            let nul_position = #first(input, 0u8);
            if !#append(&mut buffer, &(input)[..]) { #trap(); }
            match nul_position {
                Some(position) => llmlang_c_string_nul_error(buffer, position),
                None => {
                    if !#append(&mut buffer, &(&[0u8])[..]) { #trap(); }
                    llmlang_c_string_from_terminated(buffer)
                }
            }
        }
    };
    let actual = emitted(file, symbol)?.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed archived C-string lowering: {actual}"
        )));
    }
    require_item(
        &file.items,
        quote! {
            fn llmlang_c_string_from_terminated(owner: Allocation<u8>) -> Result<CString, std::ffi::NulError> {
                let bytes = llmlang_allocation_into_values(owner);
                Ok(CString::from_vec_with_nul(bytes).expect("C-string buffer must have exactly one final NUL"))
            }
        },
    )?;
    require_item(
        &file.items,
        quote! {
            fn llmlang_c_string_nul_error(owner: Allocation<u8>, position: usize) -> Result<CString, std::ffi::NulError> {
                let bytes = llmlang_allocation_into_values(owner);
                let error = CString::new(bytes).expect_err("C-string error buffer must contain a NUL");
                assert_eq!(error.nul_position(), position, "C-string error must identify the first NUL");
                Err(error)
            }
        },
    )?;
    let [first, append, trap] = calls;
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "owned_c_string",
            "capacity": {"input_length": 0, "extra_bytes": 1},
            "scan": {"call": first, "needle": 0, "position": "first"},
            "copy": {"call": append, "input": 0},
            "on_append_failure": trap,
            "outcomes": [
                {"kind": "nul_error", "input": "original_bytes", "position": "first_match"},
                {"kind": "terminated", "append": [0], "move": "allocation"}
            ],
        }
    }))
}

/// Compare independently recovered native behavior and canonical named source under the same pins.
pub(super) fn compare(package: &Package) -> Result<(String, String)> {
    let (output, calls) = lower(package)?;
    let row = &package.tables["functions"][IMPLEMENTATION];
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing C-string source"))?;
    let (named, ast) =
        NamedFunctionText::from_c_string(source, &signature, calls.clone()).map_err(validation)?;
    for (from, to) in [
        (" + 1", " + 0"),
        ("input, 0u8", "input, 1u8"),
        ("&[0u8]", "&[1u8]"),
        ("buffer, position", "buffer, 0"),
    ] {
        let changed = source.replace(from, to);
        assert_ne!(changed, source, "{from}");
        assert!(
            NamedFunctionText::from_c_string(&changed, &signature, calls.clone()).is_err(),
            "{from}"
        );
    }
    let mut candidate = SemanticFunction::new(
        row["function_signature_hash"]
            .as_str()
            .expect("C-string signature hash"),
        ast.clone(),
        row["provided_contract_hash"]
            .as_str()
            .expect("C-string contract"),
        "",
        "",
    )
    .map_err(validation)?;
    candidate.named_text = Some(named);
    candidate.validate().map_err(validation)?;
    let refused = llmlang_spg::unified_record_proto_json(
        &package.manifest,
        "functions",
        &candidate.impl_hash,
        &candidate.to_row().map_err(validation)?,
    )
    .expect_err("the C-string comparison cannot enter executable admission");
    assert!(
        refused
            .to_string()
            .contains("owned C-string conversion is available only for comparison"),
        "{refused}"
    );
    let file = syn::parse_file(&output.source).map_err(validation)?;
    Ok((
        body_hash(&historical(&file, &calls)?).map_err(validation)?,
        body_hash(&ast).map_err(validation)?,
    ))
}

/// Observe first-NUL selection and lossless ownership transfer at both optimization levels.
#[test]
fn archived_c_string_preserves_input_bytes_and_first_nul() -> Result<()> {
    let package = Server::load_snapshot(
        &std::path::Path::new(super::native_projection::PACKAGES).join("stdlib"),
    )?
    .0
    .package();
    let (output, _) = lower(&package)?;
    let symbol = native::source_symbol(IMPLEMENTATION);
    let downstream = quote! {
        fn main() {
            let alphabet = [0u8, 1, 0x80, 0xff];
            for length in 0..=5 {
                for mut code in 0..4usize.pow(length) {
                    let mut input = vec![0u8; length as usize];
                    for byte in &mut input {
                        *byte = alphabet[code % alphabet.len()];
                        code /= alphabet.len();
                    }
                    match (input.iter().position(|byte| *byte == 0), archived::#symbol(&input)) {
                        (None, Ok(value)) => {
                            let mut expected = input.clone();
                            expected.push(0);
                            assert_eq!(value.into_bytes_with_nul(), expected);
                        }
                        (Some(position), Err(error)) => {
                            assert_eq!(error.nul_position(), position);
                            assert_eq!(error.into_vec(), input);
                        }
                        _ => panic!("C-string conversion returned the wrong branch"),
                    }
                }
            }
        }
    };
    let root = super::tests::private_state_directory();
    let source = root.path().join("c-string.rs");
    fs::write(
        &source,
        format!("mod archived {{\n{}\n}}\n{downstream}", output.source),
    )?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let executable = root.path().join("c-string");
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
