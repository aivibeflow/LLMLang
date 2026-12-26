//! U018 comparison for the archived table-record JSON renderer.

use super::{
    bootstrap_calls,
    bootstrap_path::{self, CONTRACT, EXTEND, PUSH, TO_VEC},
    bootstrap_projector_equivalence::historical_body,
    changes,
    framing_projection::{emitted, Bootstrap, OWNER},
    native,
    native_projection::shipped,
    obligations, validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::framing_record::project,
    semantic_identity::{body_hash, SemanticFunction},
};
use quote::{quote, ToTokens};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, Block, ItemFn, Visibility};

pub(super) const RECORD: &str = "df1b3235ebfd7b06f50b28867d93dc3ac142669007a2ad3b43e78aa7f9987465";
const SIGNATURE: &str = "177e5dee37d6328b164d4cac7323d02713357ef283a73214ed0731c6dfb81ea6";
const CERTIFICATE: &str = "c1d64056d7e173fa49d4275ebc24f629fff935c6f9061dcb77889281798ea72b";
const BOUNDARY: &str = "f3e694fc1aa6ad3ea887f2b4cec91a748f38460ad4edbe0246f1fed9909e4178";
const DIRECT: [(&str, usize); 2] = [(CERTIFICATE, 2), (BOUNDARY, 2)];
const VECTORS: [(&str, &str, &str); 3] = [
    (
        TO_VEC,
        "stdlib.to_vec",
        "<T>(value: CloneSequence<T>) -> Vector<T>",
    ),
    (
        PUSH,
        "stdlib.push_value",
        "<T>(output: MutVector<T>, value: T) -> Unit",
    ),
    (
        EXTEND,
        "stdlib.extend_from_slice",
        "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit",
    ),
];
const ALLOCATION_TRAP: &str = "39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324";
const ARCHIVE_CLOSURE: [&str; 19] = [
    "0fbbeeabeabd11017d2640e4bb32e29928d3ea0554ce2b1513a63c31b33b9f36",
    "49990f8e8880d104d1dbb6e0ab15953b4729c50f6143494ee2b44e049dd89c89",
    "4c2f64de640216bbd3c57a0ecac833be1c9a451b5f44e930c5d116e0b6d36e5c",
    "511e67e98575eefc489ce9ea3fa2beeb8730faf80ee4dcd915c58c521a4567a7",
    "55e78dd951522e79c08aa5f8cffb519b20e67079b7346fd5585002f7c5ac5086",
    "6ec7526b361df0cad58bdd6a350814334d4e02b98e0ff25e43afc42c69525b3d",
    "8004ea00af9376696ddb97a1fee110d4542e400ea646e36dbc8674966e33e3f9",
    "8506c4516fc1cd90a0cf6ff3eb0f69052d85a9aa742e18665dff440d52b5cbc4",
    "877d265053498029f6b2e3b1a661ab31fc84e0d6576ade70ad894098e544b133",
    "970249afa0cc164d0e6f6d4d260c991fb473a52f76d3c1ec86bb5eaa5802bc2d",
    "a80b34f9f6c5025beaeda5747b1e8a1006c609118f090df8f1067a322a09b10b",
    "a81e2688e986d4fb3f5e6231acfa386e11533b524aba594566cc6382cc368852",
    CERTIFICATE,
    "c9fc831d7d10dcf0d454dabcf877c0cf2dd5d8a1fb6e5b1c7f8fb3cb9b492a7e",
    RECORD,
    "e2c7a5f268e8edd90d5ef82444f6c88853fee71124074b6cd5c3eeed6a3539ba",
    "eb670e00848743aa4ecd7b6b6e7fa7f31833160097b7edbd0c6be3a8d5b88384",
    BOUNDARY,
    "f899d4d0f546ef147a542a47e810b045afe3d1ac9988d143f0e9d284b5b8c26a",
];

/// Lower only the private renderer and its pinned, pure serialization closure.
fn lower(package: &Package) -> Result<Bootstrap> {
    let program = shipped(OWNER, package)?;
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    super::stdio_entry_projection::load_dependencies(&mut server)?;
    let linked = server.combined_package(&program)?;
    let bindings = server.native_catalogs(&program)?;
    let output = native::lower(
        OWNER,
        &linked,
        &BTreeMap::from([("bootstrap_spg_framing.archive_record".into(), RECORD.into())]),
        &bindings,
        &server.native_owners(&program, &linked)?,
        native::LINUX_X86_64,
        None,
        None,
        None,
    )?;
    let expected = ARCHIVE_CLOSURE
        .into_iter()
        .chain([ALLOCATION_TRAP])
        .chain(VECTORS.map(|(pin, _, _)| pin))
        .collect::<BTreeSet<_>>();
    if output.executable
        || !output.imports.is_empty()
        || output
            .calls
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            != expected
        || output
            .calls
            .values()
            .flatten()
            .any(|edge| !expected.contains(edge.callee_impl_hash.as_str()))
    {
        return Err(validation(
            "changed private framing record dependency closure",
        ));
    }
    Ok(Bootstrap {
        output,
        linked,
        root: RECORD.into(),
        bindings,
    })
}

fn check_archive(package: &Package, bootstrap: &Bootstrap) -> Result<()> {
    let row = &package.tables["functions"][RECORD];
    let signature = package.function_signature(row).map_err(validation)?;
    if llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        || row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != CONTRACT
        || changes::function_identity(&signature.typed, &row["canonical_body"], CONTRACT, ("", ""))?
            != RECORD
        || package.tables["bindings"]
            .values()
            .any(|binding| binding["impl_hash"] == RECORD)
        || !native::slice_len_is_intrinsic(
            &package.manifest.language_version,
            &bootstrap.bindings.interfaces[RECORD],
        )
    {
        return Err(validation("changed private archived framing record"));
    }
    let emitted = &bootstrap.output.calls[RECORD];
    let resolved = native::resolved_calls(OWNER, &bootstrap.linked, row, &bootstrap.bindings)?;
    let stored = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == RECORD)
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    if emitted != &resolved
        || emitted.len() != DIRECT.len() + VECTORS.len()
        || obligations::rows(
            &bootstrap.linked,
            &BTreeMap::from([(RECORD.into(), resolved)]),
        )? != stored
        || DIRECT.iter().any(|(id, _)| {
            !emitted.iter().any(|call| {
                call.callee_impl_hash == *id
                    && call.required_contract_hash == CONTRACT
                    && call.binding.is_none()
            })
        })
    {
        return Err(validation("changed private framing record obligations"));
    }
    let expected = bootstrap_calls::verification_vectors(package)?;
    for (id, name, signature) in VECTORS {
        if bootstrap_path::requirement(bootstrap, RECORD, id, name, signature)? != expected[name] {
            return Err(validation("changed archived record vector import"));
        }
    }
    Ok(())
}

fn project_emitted(item: &ItemFn) -> Result<Value> {
    let symbol = native::source_symbol(RECORD);
    let expected: syn::Signature = parse_quote!(
        fn #symbol(record: &[u8], mode: u8, fields: &[u8], omit_key: bool) -> Vec<u8>
    );
    // The isolated lowering names the private archive row as its comparison
    // root. Its generated Rust function has the visibility of that local root.
    if !matches!(item.vis, Visibility::Public(_))
        || !item.attrs.is_empty()
        || item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(validation(format!(
            "changed emitted framing record prototype: {} {}",
            item.vis.to_token_stream(),
            item.sig.to_token_stream()
        )));
    }
    let recovered = historical_body(item, &DIRECT)?;
    project(&recovered).map_err(validation)
}

fn check_comparison_only(body: &Value) -> Result<()> {
    let mut malformed = body.clone();
    malformed["body"]["tokens"]
        .as_array_mut()
        .expect("token array")
        .clear();
    if body_hash(&malformed).is_ok() {
        return Err(validation(
            "framing record accepted changed canonical tokens",
        ));
    }
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .map_err(validation)?;
    let function =
        SemanticFunction::new(SIGNATURE, body.clone(), CONTRACT, "", "").map_err(validation)?;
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
                .contains("archived framing record is available only for comparison")
        }) {
            return Err(validation(
                "framing record comparison reached storage or graph admission",
            ));
        }
    }
    Ok(())
}

/// Compare the complete archive source and isolated native Rust, using the same immutable pins.
pub(super) fn compare(package: &Package) -> Result<(String, String)> {
    let bootstrap = lower(package)?;
    check_archive(package, &bootstrap)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    super::stdlib_projection::require_item(
        &file.items,
        quote!(
            type Usize = usize;
        ),
    )?;
    let item = emitted(&file, native::source_symbol(RECORD))?;
    let historical = project_emitted(item)?;
    let source = package.tables["functions"][RECORD]["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived framing record source"))?;
    for (original, replacement) in [
        ("[4, 1, 3, 0, 5, 2]", "[1, 4, 3, 0, 5, 2]"),
        ("fields[28] == 0", "fields[28] != 0"),
        ("omit_key && field == 0", "omit_key && field == 1"),
        ("part < 4", "part < 3"),
        ("mode == 18 && field == 5", "mode == 18 && field == 4"),
        ("mode == 16 && field == 3", "mode == 16 && field == 2"),
        (CERTIFICATE, BOUNDARY),
    ] {
        let changed = source.replace(original, replacement);
        let parsed: Block = syn::parse_str(&changed).map_err(validation)?;
        if changed == source || project(&parsed).is_ok() {
            return Err(validation(format!(
                "framing record accepted a changed operation: {original}"
            )));
        }
    }
    let named = project(&syn::parse_str(source).map_err(validation)?).map_err(validation)?;
    check_comparison_only(&named)?;
    if historical != named {
        return Err(validation("changed framing record body identity"));
    }
    Ok((
        body_hash(&historical).map_err(validation)?,
        body_hash(&named).map_err(validation)?,
    ))
}

/// Exercise full JSON output, omission and delegated validation through the emitted root.
#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
#[test]
fn archived_framing_record_renders_json_and_rejects_bad_delegates() -> Result<()> {
    use super::native_projection::PACKAGES;
    use std::{fs, path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?
        .0
        .package();
    let bootstrap = lower(&package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let symbol = native::source_symbol(RECORD);
    let item = emitted(&file, symbol.clone())?;
    project_emitted(item)?;
    let mut changed = item.clone();
    let original = changed.block.to_token_stream().to_string();
    let altered = original.replace(
        &native::source_symbol(CERTIFICATE).to_string(),
        &native::source_symbol(BOUNDARY).to_string(),
    );
    assert_ne!(altered, original);
    changed.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
    assert!(project_emitted(&changed).is_err());

    let witness = quote! {
        fn render(mode: u8, omit: bool, values: &[&[u8]]) -> Vec<u8> {
            let mut record = Vec::new();
            let mut fields = Vec::new();
            for value in values {
                fields.extend_from_slice(&(record.len() as u32).to_le_bytes());
                fields.extend_from_slice(&(value.len() as u32).to_le_bytes());
                record.extend_from_slice(value);
            }
            #symbol(&record, mode, &fields, omit)
        }

        fn field(tag: u8, bytes: &[u8]) -> Vec<u8> {
            let mut field = vec![tag];
            let mut length = bytes.len();
            while length >= 128 {
                field.push((length as u8 & 127) | 128);
                length >>= 7;
            }
            field.push(length as u8);
            field.extend_from_slice(bytes);
            field
        }

        #[test]
        fn cases() {
            let function: [&[u8]; 6] = [b"impl", b"\"\\\x08\t\n\x0c\r\0", b"provided", b"signature", b"arch", b"os"];
            assert_eq!(render(1, false, &function), br#"{"arch":"arch","canonical_body":"\"\\\b\t\n\f\r\u0000","function_signature_hash":"signature","impl_hash":"impl","os":"os","provided_contract_hash":"provided"}"#);
            assert_eq!(render(1, true, &function), br#"{"arch":"arch","canonical_body":"\"\\\b\t\n\f\r\u0000","function_signature_hash":"signature","os":"os","provided_contract_hash":"provided"}"#);
            assert_eq!(render(6, false, &[b"contract", b"kind"]), br#"{"contract_hash":"contract","contract_kind":"kind","review_records":[],"user_request_texts":[]}"#);

            let certificate = [field(10, b"fmt"), field(18, b"foo")].concat();
            let run = [b"run".as_slice(), b"obligation", b"pass", b"toolchain", b"time", &certificate[..]];
            assert_eq!(render(18, false, &run), br#"{"certificate":{"format":"fmt","payload":"Zm9v"},"checked_at":"time","obligation_hash":"obligation","run_id":"run","status":"pass","toolchain_digest":"toolchain"}"#);
            assert_eq!(render(18, false, &[b"run", b"obligation", b"pass", b"toolchain", b"time", b""]), br#"{"checked_at":"time","obligation_hash":"obligation","run_id":"run","status":"pass","toolchain_digest":"toolchain"}"#);
            let invalid_certificate = [field(10, b"fmt"), field(26, b"foo")].concat();
            assert!(render(18, false, &[b"run", b"obligation", b"pass", b"toolchain", b"time", &invalid_certificate]).is_empty());

            let inner = field(10, b"text");
            let clause = [field(10, b"kind"), field(18, &inner)].concat();
            let declaration = [field(10, &inner), field(18, &inner), field(26, &clause), field(34, &inner)].concat();
            let outcome = field(10, b"result");
            let syscall = [
                field(10, b"op"), field(26, b"contract"), field(34, b"primitive"),
                field(42, &outcome), field(66, &declaration),
            ].concat();
            let entry = field(10, &syscall);
            let member = [field(10, b"legacy"), field(18, b"reference")].concat();
            let assumption = [
                field(10, b"implementation"), field(18, b"commit"), field(50, &member), field(58, &entry),
            ].concat();
            let boundary = field(50, &assumption);
            assert_eq!(render(16, false, &[b"C", b"R", b"kind", &boundary]), br#"{"contract_hash":"C","kind":"kind","predicate":{"syscall_boundary":{"abi_call_sources":[],"abi_error_sources":[],"assumptions":[],"entry":{"declaration":{"conditions":{"sources":[],"text":"text"},"errors":{"clause":{"sources":[],"text":"text"},"kind":"kind"},"observable_effects":{"sources":[],"text":"text"},"success":{"sources":[],"text":"text"}},"effects":[],"number":0,"outcome":{"kind":"result"},"primitive_implementation_hash":"primitive","provided_contract_hash":"contract","sources":[],"state":"recorded","syscall":"op"},"implementation_hash":"implementation","kernel_commit":"commit","legacy_builtin_implementations":{"legacy":"reference"}}},"rule_hash":"R"}"#);
            assert!(render(16, false, &[b"C", b"R", b"kind", &boundary[..boundary.len() - 1]]).is_empty());
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("record_witness.rs");
    let binary = directory.path().join("record_witness");
    fs::write(&source, format!("{}\n{witness}", bootstrap.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let build = Command::new(&rustc)
            .args(["--test", "--edition=2021", "-C", optimization])
            .arg(&source)
            .arg("-o")
            .arg(&binary)
            .output()?;
        assert!(
            build.status.success(),
            "{optimization}: {}",
            String::from_utf8_lossy(&build.stderr)
        );
        let run = Command::new(&binary).output()?;
        assert!(
            run.status.success(),
            "{optimization}: {} {}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }
    Ok(())
}
