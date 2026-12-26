//! U018 comparison of archived wire-field collection renderers.

use super::{
    bootstrap_calls,
    bootstrap_path::{self, CONTRACT, EXTEND, PUSH, TO_VEC},
    bootstrap_projector_equivalence::historical_body,
    changes,
    framing_projection::{emitted, Bootstrap, OWNER},
    native,
    native_projection::{shipped, PACKAGES},
    obligations, validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::framing_collection::Schema,
    semantic_identity::{body_hash, SemanticFunction},
};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Block, ItemFn, Type,
};

const TRAP_SECTION: &str = "877d265053498029f6b2e3b1a661ab31fc84e0d6576ade70ad894098e544b133";
const SOURCE_SECTION: &str = "a81e2688e986d4fb3f5e6231acfa386e11533b524aba594566cc6382cc368852";
const CLAUSE_SECTION: &str = "0fbbeeabeabd11017d2640e4bb32e29928d3ea0554ce2b1513a63c31b33b9f36";
const DECLARATION_SECTION: &str =
    "6ec7526b361df0cad58bdd6a350814334d4e02b98e0ff25e43afc42c69525b3d";
const COMMANDS_SECTION: &str = "e2c7a5f268e8edd90d5ef82444f6c88853fee71124074b6cd5c3eeed6a3539ba";
const OUTCOME_SECTION: &str = "511e67e98575eefc489ce9ea3fa2beeb8730faf80ee4dcd915c58c521a4567a7";
const SYSCALL_SECTION: &str = "970249afa0cc164d0e6f6d4d260c991fb473a52f76d3c1ec86bb5eaa5802bc2d";
const SYSCALL_DISPLAY: &str = "f899d4d0f546ef147a542a47e810b045afe3d1ac9988d143f0e9d284b5b8c26a";
const SYSCALL_ASSUMPTION: &str = "8004ea00af9376696ddb97a1fee110d4542e400ea646e36dbc8674966e33e3f9";
const SYSCALL_BOUNDARY: &str = "f3e694fc1aa6ad3ea887f2b4cec91a748f38460ad4edbe0246f1fed9909e4178";
const ROOTS: [(&str, &str, Schema); 10] = [
    ("trap", TRAP_SECTION, Schema::TrapBoundary),
    ("source", SOURCE_SECTION, Schema::SourceText),
    ("clause", CLAUSE_SECTION, Schema::Clause),
    ("declaration", DECLARATION_SECTION, Schema::Declaration),
    ("commands", COMMANDS_SECTION, Schema::Commands),
    ("outcome", OUTCOME_SECTION, Schema::Outcome),
    ("recorded_syscall", SYSCALL_SECTION, Schema::RecordedSyscall),
    ("syscall_display", SYSCALL_DISPLAY, Schema::SyscallDisplay),
    (
        "syscall_assumption",
        SYSCALL_ASSUMPTION,
        Schema::SyscallAssumption,
    ),
    (
        "syscall_boundary",
        SYSCALL_BOUNDARY,
        Schema::SyscallBoundary,
    ),
];
const PREVIOUS_BODIES: [(&str, &str); 8] = [
    (
        TRAP_SECTION,
        "1beb645bd97487f204ea24f5da449327295100b5e14a3afdccada8bdab5e3c7d",
    ),
    (
        SOURCE_SECTION,
        "886ec055cf4e62eb5fc09e9beff4acc9d65946c5b7b1627c39abf72051ba8fc1",
    ),
    (
        CLAUSE_SECTION,
        "88440dd4594b9138a44621009355ad38bc4422fc3000a569ee07b62bdfc1efff",
    ),
    (
        DECLARATION_SECTION,
        "a48f555d1d1de70c9a42639fc91eeb430d4d8fccbb1fb629cc8113349953f24c",
    ),
    (
        COMMANDS_SECTION,
        "c418053ba504f37320a4c2a8d4f1e04937d55de193da763ebc9aba71555ee2d7",
    ),
    (
        OUTCOME_SECTION,
        "bb38e73ad44f34d83d96df2758c6a8e92769732ca0c339da8505892e73c1f8fe",
    ),
    (
        SYSCALL_SECTION,
        "0d6b1054d9308ce4fa957fa88677a95d322edcb62074a79c68de0f2522ac0338",
    ),
    (
        SYSCALL_DISPLAY,
        "e093776a90db5146bd6ee3181e29de415e556e039998b3dc3ef3edee15c6392d",
    ),
];
const SIGNATURE: &str = "e9fd936566182020687c30a316cab3b0dc65db8d9c76a51f2f23fafb8084d42e";
const DIRECT: [(&str, usize); 5] = [
    (
        "49990f8e8880d104d1dbb6e0ab15953b4729c50f6143494ee2b44e049dd89c89",
        2,
    ),
    (
        "55e78dd951522e79c08aa5f8cffb519b20e67079b7346fd5585002f7c5ac5086",
        1,
    ),
    (
        "4c2f64de640216bbd3c57a0ecac833be1c9a451b5f44e930c5d116e0b6d36e5c",
        3,
    ),
    (
        "8506c4516fc1cd90a0cf6ff3eb0f69052d85a9aa742e18665dff440d52b5cbc4",
        2,
    ),
    (
        "c9fc831d7d10dcf0d454dabcf877c0cf2dd5d8a1fb6e5b1c7f8fb3cb9b492a7e",
        3,
    ),
];
const UTF8: &str = "a80b34f9f6c5025beaeda5747b1e8a1006c609118f090df8f1067a322a09b10b";
const ALLOCATION_TRAP: &str = "39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324";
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

/// Pin the nested private edges independently of the comparison grammar.
fn nested_calls(implementation: &str) -> &'static [(&'static str, usize)] {
    match implementation {
        CLAUSE_SECTION => &[(SOURCE_SECTION, 2)],
        DECLARATION_SECTION => &[(SOURCE_SECTION, 2), (CLAUSE_SECTION, 2)],
        COMMANDS_SECTION => &[(DECLARATION_SECTION, 2)],
        OUTCOME_SECTION => &[(TRAP_SECTION, 2), (COMMANDS_SECTION, 2)],
        SYSCALL_SECTION => &[(DECLARATION_SECTION, 2), (OUTCOME_SECTION, 2)],
        SYSCALL_DISPLAY => &[(SYSCALL_SECTION, 2)],
        SYSCALL_ASSUMPTION => &[(SYSCALL_DISPLAY, 2)],
        SYSCALL_BOUNDARY => &[(SYSCALL_ASSUMPTION, 2)],
        _ => &[],
    }
}

/// Lower only private collection roots and their wire, JSON and vector dependencies.
fn lower(package: &Package) -> Result<Bootstrap> {
    let program = shipped(OWNER, package)?;
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    // The archived stdlib manifest requires the original syscalls and Darwin
    // declarations in the catalog. The selected roots reach neither.
    super::stdio_entry_projection::load_dependencies(&mut server)?;
    let linked = server.combined_package(&program)?;
    let bindings = server.native_catalogs(&program)?;
    let roots = ROOTS
        .map(|(name, implementation, _)| {
            (
                format!("bootstrap_spg_framing.archive_{name}_section"),
                implementation.into(),
            )
        })
        .into_iter()
        .collect();
    let output = native::lower(
        OWNER,
        &linked,
        &roots,
        &bindings,
        &server.native_owners(&program, &linked)?,
        native::LINUX_X86_64,
        None,
        None,
        None,
    )?;
    let expected = ROOTS
        .map(|(_, implementation, _)| implementation)
        .into_iter()
        .chain([UTF8, ALLOCATION_TRAP])
        .chain(DIRECT.map(|(implementation, _)| implementation))
        .chain(VECTORS.map(|(implementation, _, _)| implementation))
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
            "changed private framing collection dependency closure",
        ));
    }
    Ok(Bootstrap {
        output,
        linked,
        root: TRAP_SECTION.into(),
        bindings,
    })
}

/// Check the unbound archived row and reproduce its exact outgoing obligations.
fn check_archive(package: &Package, bootstrap: &Bootstrap, implementation: &str) -> Result<()> {
    let row = &package.tables["functions"][implementation];
    let signature = package.function_signature(row).map_err(validation)?;
    if llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        || row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != CONTRACT
        || changes::function_identity(&signature.typed, &row["canonical_body"], CONTRACT, ("", ""))?
            != implementation
        || package.tables["bindings"]
            .values()
            .any(|binding| binding["impl_hash"] == implementation)
        || !native::slice_len_is_intrinsic(
            &package.manifest.language_version,
            &bootstrap.bindings.interfaces[implementation],
        )
    {
        return Err(validation(
            "changed private archived framing collection row",
        ));
    }
    let emitted = &bootstrap.output.calls[implementation];
    let resolved = native::resolved_calls(OWNER, &bootstrap.linked, row, &bootstrap.bindings)?;
    let stored = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| {
            row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation
        })
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    let nested = nested_calls(implementation);
    if emitted != &resolved
        || emitted.len() != DIRECT.len() + nested.len() + VECTORS.len()
        || obligations::rows(
            &bootstrap.linked,
            &BTreeMap::from([(implementation.into(), resolved)]),
        )? != stored
        || DIRECT.iter().chain(nested).any(|(id, _)| {
            !emitted.iter().any(|call| {
                call.callee_impl_hash == *id
                    && call.required_contract_hash == CONTRACT
                    && call.binding.is_none()
            })
        })
    {
        return Err(validation("changed private framing collection obligations"));
    }
    let expected = bootstrap_calls::verification_vectors(package)?;
    for (id, name, signature) in VECTORS {
        if bootstrap_path::requirement(bootstrap, implementation, id, name, signature)?
            != expected[name]
        {
            return Err(validation("changed archived collection vector import"));
        }
    }
    Ok(())
}

/// Reverse only native primitive type spellings, keeping their widths and operands.
struct RestoreScalarTypes;

impl VisitMut for RestoreScalarTypes {
    fn visit_type_mut(&mut self, kind: &mut Type) {
        match kind {
            Type::Path(path) if path.qself.is_none() && path.path.is_ident("u8") => {
                *kind = parse_quote!(U8);
            }
            Type::Path(path) if path.qself.is_none() && path.path.is_ident("u64") => {
                *kind = parse_quote!(U64);
            }
            _ => visit_mut::visit_type_mut(self, kind),
        }
    }
}

/// Invert checked native call veneers and recover the complete archive grammar.
fn project_emitted(item: &ItemFn, implementation: &str, schema: Schema) -> Result<Value> {
    let symbol = native::source_symbol(implementation);
    let expected: syn::Signature = parse_quote!(fn #symbol(input: &[u8], prefix: &[u8]) -> Vec<u8>);
    if item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("changed emitted framing collection prototype"));
    }
    let mut calls = DIRECT.to_vec();
    calls.extend_from_slice(nested_calls(implementation));
    let mut recovered = historical_body(item, &calls)?;
    RestoreScalarTypes.visit_block_mut(&mut recovered);
    schema.project(&recovered).map_err(validation)
}

/// Refuse malformed comparison shapes and verify the exact shape cannot authorize publication.
fn check_comparison_only(body: &Value) -> Result<()> {
    let mut wrong_fields = body.clone();
    let fields = wrong_fields["body"]["fields"]
        .as_array_mut()
        .expect("framing fields");
    if fields.len() == 1 {
        fields[0]["name"] = json!("wrapped");
    } else {
        fields.swap(0, 1);
    }
    let mut wrong_accounting = body.clone();
    wrong_accounting["body"]["scan"]["accounting"] = json!("ignore_unknown");
    let mut wrong_provider = body.clone();
    wrong_provider["body"]["calls"][0]["impl_hash"] = json!(DIRECT[1].0);
    let mut malformed = vec![wrong_fields, wrong_accounting, wrong_provider];
    if body["body"]["nested_renderers"].is_object() {
        let mut wrong_nested = body.clone();
        wrong_nested["body"]["nested_renderers"]["calls"][0]["required_contract_hash"] =
            json!(SIGNATURE);
        let mut wrong_failure = body.clone();
        wrong_failure["body"]["nested_renderers"]["on_empty"] = json!("continue");
        malformed.extend([wrong_nested, wrong_failure]);
    }
    if body["body"]["output_framing"].is_string() {
        let mut wrong_framing = body.clone();
        wrong_framing["body"]
            .as_object_mut()
            .expect("framing body")
            .remove("output_framing");
        malformed.push(wrong_framing);
    }
    if malformed.iter().any(|changed| body_hash(changed).is_ok()) {
        return Err(validation(
            "framing collection accepted malformed comparison evidence",
        ));
    }
    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let mut package = Package::empty(manifest)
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
                .contains("archived framing collection is available only for comparison")
        }) {
            return Err(validation(
                "framing collection comparison reached storage or graph admission",
            ));
        }
    }
    Ok(())
}

/// Reproduce complete archive comparisons and their negative source controls.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let bootstrap = lower(package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    super::stdlib_projection::require_item(
        &file.items,
        quote!(
            type Usize = usize;
        ),
    )?;
    ROOTS
        .into_iter()
        .map(|(_, implementation, schema)| {
            check_archive(package, &bootstrap, implementation)?;
            let source = package.tables["functions"][implementation]["canonical_body"]
                .as_str()
                .ok_or_else(|| validation("missing archived collection source"))?;
            for (original, replacement) in [
                ("32768", "32767"),
                ("tag < previous", "tag <= previous"),
                ("accounted += end - cursor", "accounted += end"),
                ("if mode == 1 { return", "if mode == 0 { return"),
                (
                    "accounted != slice::len(input)",
                    "accounted < slice::len(input)",
                ),
                ("b','", "b';'"),
            ] {
                let changed = source.replace(original, replacement);
                let syntax: Block = syn::parse_str(&changed).map_err(validation)?;
                if changed == source || schema.project(&syntax).is_ok() {
                    return Err(validation(format!(
                        "framing collection accepted a changed operation: {original}"
                    )));
                }
            }
            for (nested, _) in nested_calls(implementation) {
                let changed = source.replace(nested, DIRECT[3].0);
                let syntax: Block = syn::parse_str(&changed).map_err(validation)?;
                if changed == source || schema.project(&syntax).is_ok() {
                    return Err(validation(
                        "framing collection accepted a changed nested pin",
                    ));
                }
            }
            if implementation == SYSCALL_DISPLAY {
                let guards: Vec<_> = source.match_indices("!true").collect();
                if guards.len() != 3 {
                    return Err(validation("changed number of archived elision guards"));
                }
                for (offset, guard) in guards {
                    let mut changed = source.to_owned();
                    changed.replace_range(offset..offset + guard.len(), "!false");
                    let syntax: Block = syn::parse_str(&changed).map_err(validation)?;
                    if schema.project(&syntax).is_ok() {
                        return Err(validation(
                            "framing collection accepted a changed elision guard",
                        ));
                    }
                }
            }
            let named: Block = syn::parse_str(source).map_err(validation)?;
            let named = schema.project(&named).map_err(validation)?;
            let historical = project_emitted(
                emitted(&file, native::source_symbol(implementation))?,
                implementation,
                schema,
            )?;
            check_comparison_only(&named)?;
            let native_hash = body_hash(&historical).map_err(validation)?;
            let named_hash = body_hash(&named).map_err(validation)?;
            if native_hash != named_hash
                || PREVIOUS_BODIES
                    .iter()
                    .any(|(previous, hash)| implementation == *previous && named_hash != *hash)
            {
                return Err(validation("changed archived framing collection identity"));
            }
            Ok((implementation.into(), (native_hash, named_hash)))
        })
        .collect()
}

/// Exercise the exact emitted collection roots and reject changed emitted operations.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_framing_collections_render_records_and_reject_bad_fields() -> Result<()> {
    use std::{fs, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?
        .0
        .package();
    let bootstrap = lower(&package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let trap = native::source_symbol(TRAP_SECTION);
    let sources = native::source_symbol(SOURCE_SECTION);
    let clause = native::source_symbol(CLAUSE_SECTION);
    let declaration = native::source_symbol(DECLARATION_SECTION);
    let commands = native::source_symbol(COMMANDS_SECTION);
    let outcome = native::source_symbol(OUTCOME_SECTION);
    let recorded_syscall = native::source_symbol(SYSCALL_SECTION);
    let syscall_display = native::source_symbol(SYSCALL_DISPLAY);
    let syscall_assumption = native::source_symbol(SYSCALL_ASSUMPTION);
    let syscall_boundary = native::source_symbol(SYSCALL_BOUNDARY);
    let trap_item = emitted(&file, trap.clone())?;
    project_emitted(trap_item, TRAP_SECTION, Schema::TrapBoundary)?;
    project_emitted(
        emitted(&file, sources.clone())?,
        SOURCE_SECTION,
        Schema::SourceText,
    )?;
    let mut changed = trap_item.clone();
    let original = changed.block.to_token_stream().to_string();
    let altered = original.replace(
        &quote!(tag < previous).to_string(),
        &quote!(tag <= previous).to_string(),
    );
    assert_ne!(altered, original);
    changed.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
    assert!(project_emitted(&changed, TRAP_SECTION, Schema::TrapBoundary).is_err());
    for (_, implementation, schema) in ROOTS.into_iter().skip(2) {
        let item = emitted(&file, native::source_symbol(implementation))?;
        project_emitted(item, implementation, schema)?;
        for (callee, _) in nested_calls(implementation) {
            let mut changed = item.clone();
            let original = changed.block.to_token_stream().to_string();
            // Substitute an allowed two-argument helper before the inverse
            // native veneer is checked against the exact nested operation.
            let altered = original.replace(
                &native::source_symbol(callee).to_string(),
                &native::source_symbol(DIRECT[3].0).to_string(),
            );
            assert_ne!(altered, original);
            changed.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
            assert!(project_emitted(&changed, implementation, schema).is_err());
        }
    }
    let mut changed = emitted(&file, syscall_display.clone())?.clone();
    let original = changed.block.to_token_stream().to_string();
    let altered = original.replacen(&quote!(!true).to_string(), &quote!(!false).to_string(), 1);
    assert_ne!(altered, original);
    changed.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
    assert!(project_emitted(&changed, SYSCALL_DISPLAY, Schema::SyscallDisplay).is_err());

    let driver = quote! {
        fn field(tag: u8, payload: &[u8]) -> Vec<u8> {
            let mut result = vec![tag];
            let mut length = payload.len();
            while length >= 128 {
                result.push((length as u8 & 127) | 128);
                length >>= 7;
            }
            result.push(length as u8);
            result.extend_from_slice(payload);
            result
        }

        #[test]
        fn collection_cases() {
            let kind = field(10, b"kind-value");
            let opaque = field(18, b"opaque");
            assert_eq!(#trap(&kind, b"prefix"), br#"prefix{"kind":"kind-value"}"#);
            assert_eq!(#trap(&[kind.clone(), opaque].concat(), b""),
                       br#"{"kind":"kind-value","trap_implementation_hash":"opaque"}"#);
            let text = field(10, b"text-value");
            let first = field(18, b"one");
            let second = field(18, b"two");
            assert_eq!(#sources(&text, b""), br#"{"sources":[],"text":"text-value"}"#);
            assert_eq!(#sources(&[text.clone(), first.clone(), second].concat(), b"prefix"),
                       br#"prefix{"sources":["one","two"],"text":"text-value"}"#);

            let outside_schema = field(26, b"unknown");
            for malformed in [
                vec![],
                kind[..kind.len() - 1].to_vec(),
                [kind.clone(), kind].concat(),
                [text.clone(), outside_schema].concat(),
                [first, text].concat(),
                vec![0; 32769],
            ] {
                assert!(#trap(&malformed, b"prefix").is_empty());
                assert!(#sources(&malformed, b"prefix").is_empty());
            }

            let inner = field(10, b"inner");
            let outer = [field(10, b"outer"), field(18, &inner)].concat();
            assert_eq!(#clause(&outer, b"prefix"),
                       br#"prefix{"clause":{"sources":[],"text":"inner"},"kind":"outer"}"#);
            let wrong_inner = [field(10, b"outer"), field(18, &field(18, b"no text"))].concat();
            assert!(#clause(&wrong_inner, b"prefix").is_empty());

            let required = [
                field(10, &field(10, b"conditions")),
                field(18, &field(10, b"success")),
                field(26, &outer),
                field(34, &field(10, b"effects")),
            ];
            let qualified = [
                required.concat(),
                field(42, &field(10, b"first")),
                field(42, &field(10, b"second")),
            ].concat();
            assert_eq!(#declaration(&qualified, b""),
                       br#"{"conditions":{"sources":[],"text":"conditions"},"errors":{"clause":{"sources":[],"text":"inner"},"kind":"outer"},"observable_effects":{"sources":[],"text":"effects"},"qualifications":[{"sources":[],"text":"first"},{"sources":[],"text":"second"}],"success":{"sources":[],"text":"success"}}"#);
            let invalid_declaration = [
                required[0].clone(),
                required[1].clone(),
                field(26, &wrong_inner),
                required[3].clone(),
            ].concat();
            assert!(#declaration(&invalid_declaration, b"prefix").is_empty());

            let command = field(10, &field(10, b"run"));
            let commands = [command.clone(), field(18, &required.concat())].concat();
            assert_eq!(#commands(&commands, b""),
                       br#"{"commands":{"run":0},"declaration":{"conditions":{"sources":[],"text":"conditions"},"errors":{"clause":{"sources":[],"text":"inner"},"kind":"outer"},"observable_effects":{"sources":[],"text":"effects"},"success":{"sources":[],"text":"success"}}}"#);
            assert!(#commands(&[command, field(18, &invalid_declaration)].concat(), b"prefix").is_empty());

            let outcome = [
                field(10, b"result"), vec![40, 1], field(98, &commands),
                field(114, &field(10, b"trap")),
            ].concat();
            let rendered_outcome = br#"{"can_fail":true,"groups":[{"commands":{"run":0},"declaration":{"conditions":{"sources":[],"text":"conditions"},"errors":{"clause":{"sources":[],"text":"inner"},"kind":"outer"},"observable_effects":{"sources":[],"text":"effects"},"success":{"sources":[],"text":"success"}}}],"kind":"result","mode":{"kind":"trap"}}"#;
            assert_eq!(#outcome(&outcome, b""), rendered_outcome);
            let bad_outcome = [field(10, b"result"), field(98, &field(10, &field(10, b"run")))].concat();
            assert!(#outcome(&bad_outcome, b"prefix").is_empty());
            let two_modes = [field(10, b"result"), field(82, b"plain"), field(114, &field(10, b"trap"))].concat();
            assert!(#outcome(&two_modes, b"prefix").is_empty());

            let record = |outcome: &[u8]| [
                field(10, b"operation"), field(26, b"contract"), field(34, b"primitive"),
                field(42, outcome), field(66, &required.concat()),
            ].concat();
            let expected = [
                &br#"prefix{"declaration":{"conditions":{"sources":[],"text":"conditions"},"errors":{"clause":{"sources":[],"text":"inner"},"kind":"outer"},"observable_effects":{"sources":[],"text":"effects"},"success":{"sources":[],"text":"success"}},"effects":[],"number":0,"outcome":"#[..],
                &rendered_outcome[..],
                &br#","primitive_implementation_hash":"primitive","provided_contract_hash":"contract","sources":[],"state":"recorded","syscall":"operation"}"#[..],
            ].concat();
            assert_eq!(#recorded_syscall(&record(&outcome), b"prefix"), expected);
            assert!(#recorded_syscall(&record(&bad_outcome), b"prefix").is_empty());
            let entry = field(10, &record(&outcome));
            assert_eq!(#syscall_display(&entry, b"prefix"), expected);
            for invalid in [
                Vec::new(),
                entry[..entry.len() - 1].to_vec(),
                [entry.clone(), entry.clone()].concat(),
                field(10, &record(&bad_outcome)),
                field(18, &record(&outcome)),
            ] {
                assert!(#syscall_display(&invalid, b"prefix").is_empty());
            }

            let assumptions = |entry: &[u8], legacy: &[u8]| [
                field(10, b"implementation"), field(18, b"commit"), field(26, b"scope"),
                field(50, legacy), field(58, entry),
            ].concat();
            let legacy = [field(10, b"legacy"), field(18, b"reference")].concat();
            let rendered_assumptions = [
                &br#"{"abi_call_sources":[],"abi_error_sources":[],"assumptions":["scope"],"entry":"#[..],
                expected.strip_prefix(b"prefix").unwrap(),
                &br#","implementation_hash":"implementation","kernel_commit":"commit","legacy_builtin_implementations":{"legacy":"reference"}}"#[..],
            ].concat();
            let assumption_record = assumptions(&entry, &legacy);
            assert_eq!(#syscall_assumption(&assumption_record, b""), rendered_assumptions);
            let boundary_record = field(50, &assumption_record);
            let rendered_boundary = [
                &br#"prefix{"syscall_boundary":"#[..], &rendered_assumptions[..], b"}",
            ].concat();
            assert_eq!(#syscall_boundary(&boundary_record, b"prefix"), rendered_boundary);
            for invalid in [
                assumptions(&field(10, &record(&bad_outcome)), &legacy),
                assumptions(&entry, &field(10, b"no value")),
            ] {
                assert!(#syscall_assumption(&invalid, b"prefix").is_empty());
                assert!(#syscall_boundary(&field(50, &invalid), b"prefix").is_empty());
            }
            assert!(#syscall_boundary(&[boundary_record.clone(), boundary_record].concat(), b"prefix").is_empty());
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("collection_witness.rs");
    let executable = directory.path().join("collection_witness");
    fs::write(&source, format!("{}\n{driver}", bootstrap.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let compiled = Command::new(&rustc)
            .args(["--test", "--edition=2021", "-C", optimization])
            .arg(&source)
            .arg("-o")
            .arg(&executable)
            .output()?;
        assert!(
            compiled.status.success(),
            "{optimization}: {}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let run = Command::new(&executable).output()?;
        assert!(
            run.status.success(),
            "{optimization}: {} {}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }
    Ok(())
}
