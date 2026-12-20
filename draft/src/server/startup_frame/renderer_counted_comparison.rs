//! Test-only reauthoring of the archived renderer on validated complete frames.

use crate::{bootstrap_calls, callable_source, dependency_upgrade, validation, Result};
use llmlang_spg::canonical_ast::{
    AstEnvelope, LoopDirection, PackageCall, Statement, AST_ENCODING_VERSION,
    BOOTSTRAP_LENGTH_CONTRACT, BOOTSTRAP_SCALAR_FRAME_RENDERER as RENDERER,
};
use quote::ToTokens;
use serde_json::Value;
use std::collections::BTreeMap;
use syn::{parse_quote, Block, Expr, Stmt};

const ARCHIVED_BODY: &str = "719388ae866ca3ad6b6f1762fa4d3eb865b6c4d0b87b4a3bbeac0b1bc9d77953";
const HEADER: usize = 4;
const RECORD: usize = 5;
const MAX_RECORDS: usize = 256;

fn same_tokens(actual: &impl ToTokens, expected: &impl ToTokens) -> bool {
    actual.to_token_stream().to_string() == expected.to_token_stream().to_string()
}

/// Replace the two cursor updates only after matching the exact outer loop shape.
fn counted(mut source: Block) -> Result<Block> {
    let changed = || validation("changed archived renderer outer cursor or loop");
    let loops: Vec<_> = source
        .stmts
        .iter()
        .enumerate()
        .filter_map(|(position, stmt)| {
            matches!(stmt, Stmt::Expr(Expr::While(_), _)).then_some(position)
        })
        .collect();
    let [position] = loops.as_slice() else {
        return Err(changed());
    };
    let position = *position;
    let before = position.checked_sub(4).ok_or_else(changed)?;
    let expected: [Stmt; 4] = [
        parse_quote!(let length = slice::len(input);),
        parse_quote!(let mut offset: Usize = 4;),
        parse_quote!(let mut index: Usize = 0;),
        parse_quote!(let mut in_block = false;),
    ];
    if !source.stmts[before..position]
        .iter()
        .zip(expected)
        .all(|(left, right)| same_tokens(left, &right))
    {
        return Err(changed());
    }
    let Stmt::Expr(Expr::While(outer), None) = &mut source.stmts[position] else {
        return Err(changed());
    };
    let condition: Expr = parse_quote!(offset < length);
    let advance_offset: Stmt = parse_quote!(offset += 5;);
    let advance_index: Stmt = parse_quote!(index += 1;);
    if outer.label.is_some()
        || !outer.attrs.is_empty()
        || !same_tokens(&outer.cond, &condition)
        || !matches!(outer.body.stmts.as_slice(), [.., a, b]
            if same_tokens(a, &advance_offset) && same_tokens(b, &advance_index))
    {
        return Err(changed());
    }
    let old_step = outer.body.stmts.len() - 2;
    outer.body.stmts.remove(old_step);
    outer
        .body
        .stmts
        .insert(0, parse_quote!(let offset: Usize = 4 + index * 5;));
    outer.cond = Box::new(parse_quote!(index < count));
    source.stmts[before + 1] = parse_quote!(let count: Usize = (length - 4) / 5;);
    Ok(source)
}

fn complete_record_count(length: usize) -> Option<usize> {
    let payload = length.checked_sub(HEADER)?;
    let count = payload / RECORD;
    ((1..=MAX_RECORDS).contains(&count) && count * RECORD == payload).then_some(count)
}

#[test]
fn renderer_counted_geometry_matches_archived_cursor() {
    for count in 1..=MAX_RECORDS {
        let length = HEADER + RECORD * count;
        assert_eq!(complete_record_count(length), Some(count));
        let mut archived_offset = HEADER;
        for index in 0..count {
            let offset = HEADER + index * RECORD;
            assert_eq!(offset, archived_offset);
            assert!(offset + (RECORD - 1) < length);
            archived_offset += RECORD;
        }
        assert_eq!(archived_offset, length);
        assert!((count - 1) / 16 < 16);
        for trailing in 1..RECORD {
            assert_eq!(complete_record_count(length + trailing), None);
        }
    }
    for length in [
        0,
        HEADER,
        HEADER + RECORD - 1,
        HEADER + RECORD * (MAX_RECORDS + 1),
    ] {
        assert_eq!(complete_record_count(length), None);
    }
}

#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
#[test]
fn counted_renderer_matches_reference_for_frames_accepted_by_archived_validator() -> Result<()> {
    use crate::{
        bootstrap_tokens::OWNER,
        framing_projection, native,
        native_projection::PACKAGES,
        scalar_source::canonical_ast_tests::{run_with_calls, InterfaceCalls},
        Server,
    };
    use llmlang_spg::canonical_ast::BOOTSTRAP_SCALAR_FRAME_VALIDATOR as VALIDATOR;
    use quote::quote;
    use serde::Deserialize;
    use std::{path::Path, process::Command};

    struct Vectors(BTreeMap<String, PackageCall>);
    impl InterfaceCalls for Vectors {
        fn resolve(&self, implementation: &str) -> Option<(&[Statement], usize)> {
            panic!("unexpected direct renderer call {implementation}")
        }

        fn package_call(&self, reference: &PackageCall, arguments: &mut [Value]) -> Value {
            assert_eq!(self.0.get(&reference.qualified_interface), Some(reference));
            match (reference.qualified_interface.as_str(), arguments) {
                ("stdlib.to_vec", [source]) => source.clone(),
                ("stdlib.extend_from_slice", [output, source]) => {
                    output
                        .as_array_mut()
                        .unwrap()
                        .extend(source.as_array().unwrap().iter().cloned());
                    Value::Null
                }
                _ => panic!("unexpected renderer requirement {reference:?}"),
            }
        }
    }

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(OWNER))?
        .0
        .package();
    let row = &package.tables["functions"][RENDERER];
    assert_eq!(row["provided_contract_hash"], BOOTSTRAP_LENGTH_CONTRACT);
    assert_eq!(
        llmlang_spg::target_scope(row).map_err(validation)?,
        ("", "")
    );
    let signature = package.function_signature(row).map_err(validation)?;
    let imports = bootstrap_calls::byte_vectors(&package)?;
    let project = |source: &str| {
        callable_source::project_with_imports(&package, signature.clone(), source, &imports)
    };
    let source = row["canonical_body"].as_str().expect("archived renderer");
    let original = project(source)?;
    assert_eq!(original.body_hash().map_err(validation)?, ARCHIVED_BODY);
    let reauthored = counted(syn::parse_str(source).map_err(validation)?)?;
    let candidate = project(&reauthored.to_token_stream().to_string())?;
    let candidate_id = candidate.body_hash().map_err(validation)?;
    assert_ne!(candidate_id, ARCHIVED_BODY);
    let [outer] = candidate
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Statement::While { measure, .. } => Some(measure),
            _ => None,
        })
        .collect::<Vec<_>>()[..]
    else {
        panic!("expected one outer loop");
    };
    assert_eq!(outer.direction, LoopDirection::IncrementToBound);
    let encoded = serde_json::to_value(AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: candidate.clone(),
    })?;
    let serialized = encoded.to_string();
    assert_eq!(
        serialized
            .matches("\"direction\":\"increment_to_bound\"")
            .count(),
        2
    );
    assert!(!serialized.contains("\"direction\":\"comparison_positive_stride\""));
    // The existing unsigned remainder refusal applies to the retained renderer expressions.
    assert!(serialized.contains("\"operator\":\"remainder\""));
    let mut sites = Vec::new();
    dependency_upgrade::sites(&encoded, "/canonical_body", &mut sites)?;
    let mut counts = BTreeMap::new();
    for (_, call) in sites {
        assert_eq!(imports.get(&call.qualified_interface), Some(&call));
        *counts.entry(call.qualified_interface).or_insert(0) += 1;
    }
    assert_eq!(
        counts,
        BTreeMap::from([
            ("stdlib.to_vec".into(), 3),
            ("stdlib.extend_from_slice".into(), 96)
        ])
    );
    for (before, after) in [
        ("offset += 5;", "offset += 4;"),
        ("while offset < length", "while offset <= length"),
        ("index += 1;", "index += 2;"),
        ("offset += 5;", "offset += 5; offset += 5;"),
    ] {
        let mutant = source.replace(before, after);
        assert_ne!(mutant, source);
        let syntax = syn::parse_str(&mutant).map_err(validation)?;
        assert!(project(&mutant).map_or(true, |body| body.body_hash().unwrap() != ARCHIVED_BODY));
        // A duplicate stride still matches the tail alone, and fails before any rewrite on the identity check above.
        if !after.contains("offset += 5; offset") {
            assert!(counted(syntax).is_err());
        }
    }
    let providers = Vectors(imports);

    #[derive(Deserialize)]
    struct Case {
        name: String,
        corpus: String,
        frame: Vec<u8>,
        helper: bool,
        arity: u8,
        expected: Option<Vec<u8>>,
        validator_expected: Option<bool>,
    }
    let reference = Command::new("python3")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"))
        .args([
            "-B",
            "-c",
            r#"
import json
import bootstrap_renderer_reference as renderer
import bootstrap_scalar_own_validator_e2e as validator

original = renderer.cases()
cases = [dict(case, corpus="renderer", validator_expected=False) for case in original]
for case in original:
    archived = bytes(case["frame"])
    if archived[:3] == b"LSC":
        frame = b"LSW" + archived[3:]
        assert renderer.render(frame, case["helper"], case["arity"]) == bytes(case["expected"]), case["name"]
        cases.append(dict(case, name="wide-" + case["name"], corpus="wide", frame=list(frame)))
for name, (frame, arity, valid) in validator.cases().items():
    cases.append(dict(name=name, corpus="validator", frame=list(frame), helper=False, arity=arity,
                      expected=list(renderer.render(frame, False, arity)) if valid else None,
                      validator_expected=valid))
print(json.dumps(cases))
"#,
        ])
        .output()
        .map_err(validation)?;
    assert!(
        reference.status.success(),
        "{}",
        String::from_utf8_lossy(&reference.stderr)
    );
    let cases: Vec<Case> = serde_json::from_slice(&reference.stdout)?;
    let probes = cases.iter().map(|case| {
        let frame = syn::LitByteStr::new(&case.frame, proc_macro2::Span::call_site());
        let arity = case.arity;
        quote!((#frame, #arity))
    });

    let emitted = framing_projection::lower_entry(OWNER, &package)?
        .output
        .source;
    let mut rust = syn::parse_file(&emitted).map_err(validation)?;
    let entries: Vec<_> = rust
        .items
        .iter_mut()
        .filter_map(|item| match item {
            syn::Item::Fn(item) if item.sig.ident == "main" => Some(item),
            _ => None,
        })
        .collect();
    let [main]: [_; 1] = entries.try_into().ok().expect("unique archived entry");
    main.sig.ident = parse_quote!(archived_main);
    let validator = native::source_symbol(VALIDATOR);
    rust.items.push(parse_quote! {
        fn main() {
            use std::io::Write;
            let frames: &[(&[u8], u8)] = &[#(#probes),*];
            for &(frame, arity) in frames {
                std::io::stdout().write_all(&[u8::from(#validator(frame, arity))]).unwrap();
            }
        }
    });
    let work = tempfile::tempdir().map_err(validation)?;
    let witness = work.path().join("validator.rs");
    let binary = work.path().join("validator");
    std::fs::write(&witness, rust.to_token_stream().to_string()).map_err(validation)?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let compiled = Command::new(rustc)
        .args(["--edition=2021", "-C", "overflow-checks=yes", "-Awarnings"])
        .arg(witness)
        .arg("-o")
        .arg(&binary)
        .output()
        .map_err(validation)?;
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let admitted = Command::new(binary).output().map_err(validation)?;
    assert!(
        admitted.status.success(),
        "{}",
        String::from_utf8_lossy(&admitted.stderr)
    );
    assert_eq!(admitted.stdout.len(), cases.len());
    let mut counts = BTreeMap::<String, [usize; 2]>::new();
    for (case, admitted) in cases.into_iter().zip(admitted.stdout) {
        assert!(admitted <= 1);
        counts.entry(case.corpus).or_default()[usize::from(admitted)] += 1;
        if let Some(expected) = case.validator_expected {
            assert_eq!(admitted == 1, expected, "{}", case.name);
        }
        if admitted == 0 {
            continue;
        }
        assert!(
            complete_record_count(case.frame.len()).is_some(),
            "{}",
            case.name
        );
        let arguments = BTreeMap::from([
            (0, serde_json::to_value(case.frame)?),
            (1, Value::Bool(case.helper)),
            (2, case.arity.into()),
        ]);
        let expected = serde_json::to_value(case.expected.expect("accepted frame reference"))?;
        for body in [&original, &candidate] {
            let (output, _) = run_with_calls(&body.statements, arguments.clone(), &providers);
            assert_eq!(output.as_ref(), Some(&expected), "{}", case.name);
        }
    }
    assert_eq!(counts["renderer"], [595, 0]);
    assert_eq!(counts["wide"].iter().sum::<usize>(), 563);
    assert!(counts["wide"].iter().all(|&count| count > 0));
    assert_eq!(counts["validator"], [12, 7]);
    println!("renderer candidate {candidate_id} [isolated, validated]: {counts:?}");
    Ok(())
}
