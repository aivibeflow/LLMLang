//! Test-only reauthoring of the archived renderer on validated complete frames.

#[path = "renderer_guarded_comparison.rs"]
mod renderer_guarded_comparison;
pub(super) use renderer_guarded_comparison::rebuild_guarded_candidate;
#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
pub(super) use renderer_guarded_comparison::emit_active_guarded_candidate;

use crate::{bootstrap_calls, callable_source, dependency_upgrade, validation, Result};
use llmlang_spg::canonical_ast::{
    AstEnvelope, LoopDirection, PackageCall, Statement, AST_ENCODING_VERSION,
    BOOTSTRAP_LENGTH_CONTRACT, BOOTSTRAP_SCALAR_FRAME_RENDERER as RENDERER,
};
use quote::ToTokens;
use serde_json::Value;
use std::collections::BTreeMap;
use syn::{parse_quote, visit_mut::VisitMut, BinOp, Block, Expr, ExprIndex, Stmt, Type};

const ARCHIVED_BODY: &str = "719388ae866ca3ad6b6f1762fa4d3eb865b6c4d0b87b4a3bbeac0b1bc9d77953";
const HEADER: usize = 4;
const RECORD: usize = 5;
const MAX_RECORDS: usize = 256;

fn same_tokens(actual: &impl ToTokens, expected: &impl ToTokens) -> bool {
    actual.to_token_stream().to_string() == expected.to_token_stream().to_string()
}

/// Replace the two cursor updates only after matching the exact outer loop shape.
fn counted(source: Block) -> Result<Block> {
    counted_with_length(source, parse_quote!(let length = slice::len(input);))
}

fn counted_with_length(mut source: Block, length: Stmt) -> Result<Block> {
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
        length,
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

fn unparenthesized(mut value: &Expr) -> &Expr {
    while let Expr::Paren(parenthesized) = value {
        value = &parenthesized.expr;
    }
    value
}

fn unparenthesized_mut(value: &mut Expr) -> &mut Expr {
    match value {
        Expr::Paren(parenthesized) => unparenthesized_mut(&mut parenthesized.expr),
        value => value,
    }
}

/// These operands contain only a local read or that read divided by sixteen.
/// Both evaluations in the replacement are pure and defined at the original width.
fn lower_remainder(index: &mut ExprIndex) -> Option<(String, bool, bool)> {
    let hex: Expr = parse_quote!(hex);
    if !index.attrs.is_empty() || !same_tokens(&index.expr, &hex) {
        return None;
    }
    let target = unparenthesized_mut(&mut index.index);
    let (target, widens) = match target {
        Expr::Cast(cast) => {
            let size: Type = parse_quote!(Usize);
            if !cast.attrs.is_empty() || !same_tokens(&cast.ty, &size) {
                return None;
            }
            (unparenthesized_mut(&mut cast.expr), true)
        }
        target => (target, false),
    };
    let Expr::Binary(remainder) = target else {
        return None;
    };
    let sixteen: Expr = parse_quote!(16);
    if !remainder.attrs.is_empty()
        || !matches!(remainder.op, BinOp::Rem(_))
        || !same_tokens(&remainder.right, &sixteen)
    {
        return None;
    }
    let dividend = &remainder.left;
    let (local, divide_first) = match unparenthesized(dividend) {
        Expr::Binary(divide)
            if divide.attrs.is_empty()
                && matches!(divide.op, BinOp::Div(_))
                && same_tokens(&divide.right, &sixteen) =>
        {
            (unparenthesized(&divide.left), true)
        }
        local => (local, false),
    };
    let Expr::Path(path) = local else {
        return None;
    };
    if !path.attrs.is_empty() || path.qself.is_some() {
        return None;
    }
    let name = path.path.get_ident()?.to_string();
    *target = parse_quote!((#dividend - ((#dividend / 16) * 16)));
    Some((name, widens, divide_first))
}

/// Require the exact ordered index uses and refuse every residual remainder.
fn without_remainders(mut source: Block) -> Result<Block> {
    const EXPECTED: [(&str, bool, bool); 12] = [
        ("first", true, false),
        ("second", true, false),
        ("value", false, false),
        ("index", false, false),
        ("byte", false, false),
        ("length", false, true),
        ("length", false, false),
        ("first", true, false),
        ("step_index", false, false),
        ("operand", false, false),
        ("third", false, false),
        ("last", false, false),
    ];
    #[derive(Default)]
    struct Rewrite {
        sites: Vec<(String, bool, bool)>,
        residual: bool,
    }
    impl VisitMut for Rewrite {
        fn visit_expr_index_mut(&mut self, index: &mut ExprIndex) {
            if let Some(site) = lower_remainder(index) {
                self.sites.push(site);
            }
            syn::visit_mut::visit_expr_index_mut(self, index);
        }

        fn visit_expr_binary_mut(&mut self, binary: &mut syn::ExprBinary) {
            self.residual |= matches!(binary.op, BinOp::Rem(_));
            syn::visit_mut::visit_expr_binary_mut(self, binary);
        }
    }
    let alphabet: Stmt = parse_quote!(let hex = b"0123456789abcdef";);
    if !source
        .stmts
        .first()
        .is_some_and(|value| same_tokens(value, &alphabet))
    {
        return Err(validation("changed renderer hexadecimal alphabet"));
    }
    let mut rewrite = Rewrite::default();
    rewrite.visit_block_mut(&mut source);
    if rewrite.residual
        || rewrite
            .sites
            .iter()
            .map(|(name, widen, divide)| (name.as_str(), *widen, *divide))
            .ne(EXPECTED)
    {
        return Err(validation(
            "changed renderer remainder order, operands, or widening",
        ));
    }
    Ok(source)
}

#[test]
fn renderer_remainder_arithmetic_preserves_unsigned_digit() {
    for byte in 0..=u8::MAX {
        let product = (byte / 16).checked_mul(16).unwrap();
        let digit = byte.checked_sub(product).unwrap();
        assert_eq!(digit, byte & 15);
        assert!(digit < 16);
    }
    // Every 64-bit unsigned x is uniquely 16*q + r, with 0 <= r <= 15.
    // Multiplication is monotone in q; the subtraction cancels the same
    // 16*q for every q and leaves r. Endpoint checks cover the full product
    // range, and every possible independent low digit is checked.
    let max_q = (1_u128 << 60) - 1;
    assert_eq!(16 * max_q + 15, u128::from(u64::MAX));
    for q in [0, max_q] {
        for r in 0..16 {
            let value = u64::try_from(q * 16 + r).unwrap();
            let product = (value / 16).checked_mul(16).unwrap();
            let digit = value.checked_sub(product).unwrap();
            assert_eq!(u128::from(digit), r);
            assert_eq!(value & 15, digit);
        }
    }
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
    let counted_body = project(&reauthored.to_token_stream().to_string())?;
    assert_eq!(
        counted_body.body_hash().map_err(validation)?,
        "6d4d8767559e548d6ee85ef794df3f785b3b72d87d339bd3bf295bb2e6bceda2"
    );
    let candidate_syntax = without_remainders(reauthored.clone())?;
    let candidate = project(&candidate_syntax.to_token_stream().to_string())?;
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
    assert!(!serialized.contains("\"operator\":\"remainder\""));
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
    let counted_source = reauthored.to_token_stream().to_string();
    for (before, after) in [
        ("first % 16", "first % 8"),
        ("first % 16", "(first as Usize) % 16"),
        ("first % 16", "input [offset] % 16"),
        ("first % 16", "first"),
    ] {
        let mutant = counted_source.replacen(before, after, 1);
        assert_ne!(mutant, counted_source);
        assert!(without_remainders(syn::parse_str(&mutant).map_err(validation)?).is_err());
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
        let helper = case.helper;
        let arity = case.arity;
        quote!((#frame, #helper, #arity))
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
    let renderer = native::source_symbol(RENDERER);
    let mut rewritten_native = framing_projection::emitted(&rust, renderer.clone())?.clone();
    rewritten_native.sig.ident = parse_quote!(counted_renderer_without_remainders);
    *rewritten_native.block = without_remainders(counted_with_length(
        *rewritten_native.block,
        parse_quote!(let length = <[_]>::len(&(input)[..]);),
    )?)?;
    rust.items.push(syn::Item::Fn(rewritten_native));
    let validator = native::source_symbol(VALIDATOR);
    rust.items.push(parse_quote! {
        fn main() {
            use std::io::Write;
            let frames: &[(&[u8], bool, u8)] = &[#(#probes),*];
            for &(frame, helper, arity) in frames {
                let admitted = #validator(frame, arity);
                if admitted {
                    assert_eq!(#renderer(frame, helper, arity),
                        counted_renderer_without_remainders(frame, helper, arity));
                }
                std::io::stdout().write_all(&[u8::from(admitted)]).unwrap();
            }
        }
    });
    let work = tempfile::tempdir().map_err(validation)?;
    let witness = work.path().join("validator.rs");
    let binary = work.path().join("validator");
    std::fs::write(&witness, rust.to_token_stream().to_string()).map_err(validation)?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let native_replay = |optimization: &str| -> Result<Vec<u8>> {
        let compiled = Command::new(&rustc)
            .args([
                "--edition=2021",
                "-C",
                "overflow-checks=yes",
                "-C",
                optimization,
                "-Awarnings",
            ])
            .arg(&witness)
            .arg("-o")
            .arg(&binary)
            .output()
            .map_err(validation)?;
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let admitted = Command::new(&binary).output().map_err(validation)?;
        assert!(
            admitted.status.success(),
            "{}",
            String::from_utf8_lossy(&admitted.stderr)
        );
        Ok(admitted.stdout)
    };
    let admitted = native_replay("opt-level=0")?;
    assert_eq!(native_replay("opt-level=3")?, admitted);
    assert_eq!(admitted.len(), cases.len());
    let mut counts = BTreeMap::<String, [usize; 2]>::new();
    for (case, admitted) in cases.into_iter().zip(admitted) {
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
        for body in [&original, &counted_body, &candidate] {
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
