//! Comparison of the counted renderer with explicit input and arithmetic guards.

use super::{counted, counted_with_length, same_tokens, without_remainders};
use crate::{validation, Result};
use quote::ToTokens;
use syn::{parse_quote, visit_mut::VisitMut, Arm, Block, Expr, ExprIndex, Lit, Pat, Stmt};

#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
#[path = "renderer_typed_native.rs"]
mod typed_native;

const COUNTED_BODY: &str = "977b3a5da5d89a6bdca1a5703bde71caa073bea11b4f47a48b3bb907b2e4fb0d";
const EMPTY: &str = "stdlib::to_vec(b\"\")";

/// Move the length check before any header read and guard only the two
/// record operations whose ranges exceed the fixed result types.
fn guarded(mut source: Block, length: Stmt, empty: Expr) -> Result<Block> {
    let count: Stmt = parse_quote!(let count: Usize = (length - 4) / 5;);
    let [cursor] = source
        .stmts
        .windows(2)
        .enumerate()
        .filter_map(|(index, window)| {
            (same_tokens(&window[0], &length) && same_tokens(&window[1], &count)).then_some(index)
        })
        .collect::<Vec<_>>()[..]
    else {
        return Err(validation(
            "expected the exact adjacent renderer length and count",
        ));
    };
    let [alphabet, reads, ..] = source.stmts.as_slice() else {
        return Err(validation("missing renderer header"));
    };
    let exact_alphabet: Stmt = parse_quote!(let hex = b"0123456789abcdef";);
    let exact_reads: Stmt = parse_quote!(let reads = input[2] == b'R';);
    if cursor <= 1 || !same_tokens(alphabet, &exact_alphabet) || !same_tokens(reads, &exact_reads) {
        return Err(validation("changed renderer alphabet or first input read"));
    }
    source.stmts.splice(cursor..cursor + 2, []);
    source.stmts.splice(
        0..0,
        [
            length,
            parse_quote!(if length < 9 || length > 1284 { return #empty; }),
            count,
            parse_quote!(if 4 + count * 5 != length { return #empty; }),
        ],
    );

    struct Locals<'a> {
        empty: &'a Expr,
        count: [usize; 2],
    }
    impl VisitMut for Locals<'_> {
        fn visit_arm_mut(&mut self, arm: &mut Arm) {
            let parameter: Pat = parse_quote!(b'p');
            let allocation: Pat = parse_quote!(b'a' | b'A');
            let Expr::Block(body) = arm.body.as_mut() else {
                return;
            };
            if arm.guard.is_none() {
                let empty = self.empty;
                let parameter_binding: Stmt = parse_quote!(let parameter = [b'p', b'0' + first];);
                let allocation_binding: Stmt = parse_quote! {
                    let length = if opcode == b'A' {
                        (first as Usize) * 256 + (second as Usize)
                    } else {
                        (first as Usize) + 1
                    };
                };
                if same_tokens(&arm.pat, &parameter)
                    && body
                        .block
                        .stmts
                        .first()
                        .is_some_and(|stmt| same_tokens(stmt, &parameter_binding))
                {
                    body.block
                        .stmts
                        .insert(0, parse_quote!(if first > 207 { return #empty; }));
                    self.count[0] += 1;
                } else if same_tokens(&arm.pat, &allocation)
                    && body
                        .block
                        .stmts
                        .first()
                        .is_some_and(|stmt| same_tokens(stmt, &allocation_binding))
                {
                    body.block
                        .stmts
                        .insert(1, parse_quote!(if length >= 4096 { return #empty; }));
                    self.count[1] += 1;
                }
            }
            syn::visit_mut::visit_arm_mut(self, arm);
        }
    }
    let mut locals = Locals {
        empty: &empty,
        count: [0; 2],
    };
    locals.visit_block_mut(&mut source);
    if locals.count != [1, 1] {
        return Err(validation(
            "expected the exact renderer parameter and allocation arithmetic",
        ));
    }
    Ok(source)
}

/// Enumerate every index or slice use in the unchanged counted substrate.
/// A new receiver or offset must have an explicit range case before reuse.
fn checked_access_inventory(source: &Block) -> Result<()> {
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct Accesses {
        input: BTreeMap<String, usize>,
        high_digits: BTreeMap<String, usize>,
        low_digits: usize,
        literal_views: usize,
        unsupported: bool,
    }
    impl VisitMut for Accesses {
        fn visit_expr_index_mut(&mut self, indexed: &mut ExprIndex) {
            let input: Expr = parse_quote!(input);
            let hex: Expr = parse_quote!(hex);
            let full: Expr = parse_quote!(..);
            if same_tokens(&indexed.expr, &input) {
                *self
                    .input
                    .entry(indexed.index.to_token_stream().to_string())
                    .or_default() += 1;
            } else if same_tokens(&indexed.expr, &hex) {
                let index = indexed.index.to_token_stream().to_string();
                if index.contains(" - ") {
                    self.low_digits += 1;
                } else {
                    *self.high_digits.entry(index).or_default() += 1;
                }
            } else if matches!(indexed.expr.as_ref(), Expr::Lit(literal) if matches!(literal.lit, Lit::ByteStr(_)))
                && same_tokens(&indexed.index, &full)
            {
                self.literal_views += 1;
            } else {
                self.unsupported = true;
            }
            syn::visit_mut::visit_expr_index_mut(self, indexed);
        }
    }
    let mut accesses = Accesses::default();
    accesses.visit_block_mut(&mut source.clone());
    let counts = |cases: &[(&str, usize)]| {
        cases
            .iter()
            .map(|(text, count)| {
                (
                    syn::parse_str::<Expr>(text)
                        .unwrap()
                        .to_token_stream()
                        .to_string(),
                    *count,
                )
            })
            .collect::<BTreeMap<_, _>>()
    };
    if accesses.unsupported
        || accesses.literal_views != 25
        || accesses.low_digits != 12
        || accesses.input
            != counts(&[
                ("2", 1),
                ("3", 1),
                ("offset", 1),
                ("offset + 1", 1),
                ("offset + 2", 1),
                ("offset + 3", 4),
                ("offset + byte_offset", 1),
            ])
        || accesses.high_digits
            != counts(&[
                ("(first / 16) as Usize", 2),
                ("(second / 16) as Usize", 1),
                ("byte / 16", 1),
                ("index / 16", 1),
                ("last / 16", 1),
                ("length / 256", 1),
                ("operand / 16", 1),
                ("step_index / 16", 1),
                ("third / 16", 1),
                ("value / 16", 1),
            ])
    {
        return Err(validation(
            "renderer access inventory differs from the bounded cases",
        ));
    }
    Ok(())
}

#[test]
fn renderer_guards_cover_exact_geometry_and_operands() {
    // The first guard excludes every length above 1284 before any subtraction.
    for length in 0_usize..=1285 {
        let mathematical = (1..=256).any(|count| 4 + 5 * count == length);
        let guarded = (9..=1284).contains(&length) && 4 + 5 * ((length - 4) / 5) == length;
        assert_eq!(guarded, mathematical);
        if guarded {
            let count = (length - 4) / 5;
            assert!(3 < length);
            for index in 0..count {
                let offset = 4 + 5 * index;
                assert!(index / 16 < 16);
                for delta in 0..5 {
                    assert!(offset + delta < length);
                }
                assert!(index + 1 <= count);
            }
            assert!((count - 1) / 16 < 16);
        }
    }
    for first in 0..=u8::MAX {
        assert_eq!(first <= 207, b'0'.checked_add(first).is_some());
        assert!(first / 16 < 16);
        let narrow = u16::from(first) + 1;
        assert!(narrow / 256 < 16);
        for second in 0..=u8::MAX {
            let wide = u16::from(first) * 256 + u16::from(second);
            assert_eq!(wide < 4096, wide / 256 < 16);
        }
    }
    // The only nested counted loop uses 1..=4 and advances once from 4 to 5.
    assert_eq!((1_u8..=4).last().unwrap().checked_add(1), Some(5));
}

pub(in crate::startup_frame) fn rebuild_guarded_candidate(
    source: Block,
    signature: &llmlang_spg::FunctionSignature,
    requirements: [llmlang_spg::canonical_ast::PackageCall; 2],
) -> Result<(
    llmlang_spg::named_function_text::NamedFunctionText,
    llmlang_spg::canonical_ast::AstEnvelope,
)> {
    let substrate = without_remainders(counted(source)?)?;
    checked_access_inventory(&substrate)?;
    let length = parse_quote!(let length = slice::len(input););
    let empty = syn::parse_str(EMPTY).map_err(validation)?;
    let guarded = guarded(substrate, length, empty)?;
    rebuild_guarded_named(&guarded, signature, requirements)
}

#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
pub(in crate::startup_frame) fn emit_active_guarded_candidate(
    body: &llmlang_spg::canonical_ast::ScalarBody,
    requirements: [&llmlang_spg::canonical_ast::PackageCall; 2],
    receipts: [&crate::obligations::ResolvedCall; 2],
) -> Result<syn::ItemFn> {
    let providers = typed_native::Providers::active(requirements, receipts)?;
    typed_native::emit(body, &providers)
}

fn rebuild_guarded_named(
    guarded: &Block,
    signature: &llmlang_spg::FunctionSignature,
    requirements: [llmlang_spg::canonical_ast::PackageCall; 2],
) -> Result<(
    llmlang_spg::named_function_text::NamedFunctionText,
    llmlang_spg::canonical_ast::AstEnvelope,
)> {
    use llmlang_spg::named_function_text::NamedFunctionText;
    use syn::TypePath;

    struct ActiveSizeSpelling;
    impl VisitMut for ActiveSizeSpelling {
        fn visit_type_path_mut(&mut self, path: &mut TypePath) {
            if path.qself.is_none() && path.path.is_ident("Usize") {
                *path = parse_quote!(USize);
            }
            syn::visit_mut::visit_type_path_mut(self, path);
        }
    }

    let mut source = guarded.clone();
    ActiveSizeSpelling.visit_block_mut(&mut source);
    NamedFunctionText::from_counted_renderer(
        &source.to_token_stream().to_string(),
        signature,
        requirements,
    )
    .map_err(validation)
}

#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
#[test]
fn guarded_renderer_defines_output_without_validator_precondition() -> Result<()> {
    use crate::{
        bootstrap_calls,
        bootstrap_tokens::OWNER,
        callable_source, dependency_upgrade, framing_projection, native,
        native_projection::PACKAGES,
        scalar_source::canonical_ast_tests::{run_with_calls, InterfaceCalls},
        Server,
    };
    use llmlang_spg::{
        canonical_ast::{
            AstEnvelope, PackageCall, Statement, AST_ENCODING_VERSION,
            BOOTSTRAP_SCALAR_FRAME_RENDERER as RENDERER,
            BOOTSTRAP_SCALAR_FRAME_VALIDATOR as VALIDATOR,
        },
        named_function_text::NamedFunctionText,
        semantic_identity::SemanticFunction,
    };
    use quote::quote;
    use serde::Deserialize;
    use serde_json::Value;
    use std::{collections::BTreeMap, path::Path, process::Command};

    struct Vectors(BTreeMap<String, PackageCall>);
    impl InterfaceCalls for Vectors {
        fn resolve(&self, implementation: &str) -> Option<(&[Statement], usize)> {
            panic!("unexpected renderer direct call {implementation}")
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
    let imports = bootstrap_calls::byte_vectors(&package)?;
    let row = &package.tables["functions"][RENDERER];
    let signature = package.function_signature(row).map_err(validation)?;
    let source: Block =
        syn::parse_str(row["canonical_body"].as_str().unwrap()).map_err(validation)?;
    let substrate = without_remainders(counted(source)?)?;
    checked_access_inventory(&substrate)?;
    let original = callable_source::project_with_imports(
        &package,
        signature.clone(),
        &substrate.to_token_stream().to_string(),
        &imports,
    )?;
    assert_eq!(original.body_hash().map_err(validation)?, COUNTED_BODY);
    let mut wrong_access = substrate.clone();
    let extra: Stmt = parse_quote!(let extra = input[4];);
    wrong_access.stmts.insert(1, extra);
    assert!(checked_access_inventory(&wrong_access).is_err());

    let length = parse_quote!(let length = slice::len(input););
    let empty = syn::parse_str(EMPTY).map_err(validation)?;
    let proposed = guarded(substrate, length, empty)?;
    let candidate = callable_source::project_with_imports(
        &package,
        signature.clone(),
        &proposed.to_token_stream().to_string(),
        &imports,
    )?;
    let candidate_id = candidate.body_hash().map_err(validation)?;
    assert_ne!(candidate_id, COUNTED_BODY);
    let named =
        NamedFunctionText::render_frame_validator_candidate(&proposed).map_err(validation)?;
    let reparsed: Block = syn::parse_str(&named).map_err(validation)?;
    assert_eq!(
        NamedFunctionText::render_frame_validator_candidate(&reparsed).map_err(validation)?,
        named
    );
    let restored =
        callable_source::project_with_imports(&package, signature.clone(), &named, &imports)?;
    assert_eq!(restored, candidate);
    assert_eq!(restored.body_hash().map_err(validation)?, candidate_id);
    let encoded = serde_json::to_value(AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: candidate.clone(),
    })?;
    let (text, rebuilt) = rebuild_guarded_named(
        &proposed,
        &signature,
        [
            imports["stdlib.to_vec"].clone(),
            imports["stdlib.extend_from_slice"].clone(),
        ],
    )?;
    assert_eq!(rebuilt.body, candidate);
    let mut current = llmlang_spg::Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .map_err(validation)?;
    let signature_hash = current
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    let mut function = SemanticFunction::new(
        &signature_hash,
        encoded.clone(),
        row["provided_contract_hash"].as_str().unwrap(),
        "x86_64",
        "linux",
    )
    .map_err(validation)?;
    function.named_text = Some(text);
    let saved = function.to_row().map_err(validation)?;
    let loaded = SemanticFunction::from_row(&function.impl_hash, &saved).map_err(validation)?;
    assert_eq!(loaded.body_hash, candidate_id);
    let mut stale = saved.clone();
    stale["named_text"]["package_references"][0]["required_contract_hash"] =
        serde_json::json!("ee".repeat(32));
    assert!(SemanticFunction::from_row(&function.impl_hash, &stale).is_err());
    let refusal = llmlang_spg::unified_record_proto_json(
        &current.manifest,
        "functions",
        &function.impl_hash,
        &saved,
    )
    .expect_err("the counted renderer must stay outside active storage");
    assert_eq!(
        refusal.to_string(),
        "functions: counted renderer is available only for comparison"
    );
    function.named_text = None;
    assert!(llmlang_spg::unified_record_proto_json(
        &current.manifest,
        "functions",
        &function.impl_hash,
        &function.to_row().map_err(validation)?,
    )
    .is_err());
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
            ("stdlib.to_vec".into(), 7),
            ("stdlib.extend_from_slice".into(), 96)
        ])
    );
    let vectors = Vectors(imports);

    #[derive(Deserialize)]
    struct Case {
        name: String,
        frame: Vec<u8>,
        helper: bool,
        arity: u8,
        expected: Vec<u8>,
    }
    let reference = Command::new("python3")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"))
        .args(["-B", "-c", r#"
import json
import bootstrap_renderer_reference as renderer
import bootstrap_scalar_own_validator_e2e as validator

cases = []
def add(name, frame, expected, helper=False, arity=255):
    cases.append(dict(name=name, frame=list(frame), helper=helper, arity=arity, expected=list(expected)))
for name, (frame, arity, valid) in validator.cases().items():
    if valid:
        add(name, frame, renderer.render(frame, False, arity), arity=arity)
constant = b"LS1\x00c\0\0\0\x07"
for length in range(9):
    add(f"length-{length}", constant[:length], b"")
for extra in range(1, 5):
    add(f"trailing-{extra}", constant + b"\0" * extra, b"")
add("257 records", constant[:4] + constant[4:] * 257, b"")
add("unknown opcode", b"LSW\x02~\0\0\0\0", b"")
for capacity in (0, 1285, 4095, 4096, 65535):
    frame = b"LSW\x02A" + capacity.to_bytes(2, "big") + b"\0\0"
    add(f"wide capacity {capacity}", frame, renderer.render(frame, False, 255) if capacity < 4096 else b"")
at_limit = b"pub fn scalar(p0: i32, p1: i32) -> Option<i32> {\n    let v00: i32 = p\xff;\n    Some(v00)\n}\n"
add("parameter addition exact limit", b"LSW\x02p\xcf\0\0\0", at_limit)
add("parameter addition overflow", b"LSW\x02p\xd0\0\0\0", b"")
for helper in (False, True):
    for arity in (0, 1, 2, 3, 255):
        for opcode in (b"c", b"C"):
            frame = b"LSW\x02" + opcode + b"\0\0\0\0"
            add(f"callee arity {arity}, helper {helper}, opcode {opcode}",
                frame, renderer.render(frame, helper, arity), helper, arity)
print(json.dumps(cases))
"#]).output().map_err(validation)?;
    assert!(
        reference.status.success(),
        "{}",
        String::from_utf8_lossy(&reference.stderr)
    );
    let cases: Vec<Case> = serde_json::from_slice(&reference.stdout)?;
    for case in &cases {
        let bindings = BTreeMap::from([
            (0, serde_json::to_value(&case.frame)?),
            (1, Value::Bool(case.helper)),
            (2, case.arity.into()),
        ]);
        let (result, _) = run_with_calls(&candidate.statements, bindings, &vectors);
        assert_eq!(
            result,
            Some(serde_json::to_value(&case.expected)?),
            "{}",
            case.name
        );
    }

    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let providers = typed_native::Providers::archive(
        &package,
        &bootstrap,
        [
            &vectors.0["stdlib.to_vec"],
            &vectors.0["stdlib.extend_from_slice"],
        ],
    )?;
    // The archive selection supplies the actual &[u8] -> Vec<u8> clone
    // and (&mut Vec<u8>, &[u8]) -> () append ABI for both witnesses.
    typed_native::check_vector_controls(&providers)?;
    assert!(typed_native::Providers::archive(
        &package,
        &bootstrap,
        [
            &vectors.0["stdlib.extend_from_slice"],
            &vectors.0["stdlib.to_vec"],
        ],
    )
    .is_err());
    let mut wrong_guard = rebuilt.body.clone();
    wrong_guard.statements.remove(1);
    assert!(typed_native::emit(&wrong_guard, &providers).is_err());
    let typed_renderer = typed_native::emit(&rebuilt.body, &providers)?;
    let mut rust = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let Some(syn::Item::Fn(main)) = rust
        .items
        .iter_mut()
        .find(|item| matches!(item, syn::Item::Fn(function) if function.sig.ident == "main"))
    else {
        return Err(validation("missing exact archived Rust entry"));
    };
    main.sig.ident = parse_quote!(archived_main);
    let renderer = native::source_symbol(RENDERER);
    let validator = native::source_symbol(VALIDATOR);
    let clone = providers.clone_symbol();
    let mut function = framing_projection::emitted(&rust, renderer.clone())?.clone();
    function.sig.ident = parse_quote!(guarded_renderer);
    let length: Stmt = parse_quote!(let length = <[_]>::len(&(input)[..]););
    let native_candidate =
        without_remainders(counted_with_length(*function.block, length.clone())?)?;
    *function.block = guarded(native_candidate, length, parse_quote!(#clone(&(b"")[..])))?;
    rust.items.push(syn::Item::Fn(function));
    rust.items.push(syn::Item::Fn(typed_renderer));

    let probes = cases.iter().map(|case| {
        let bytes = |value: &[u8]| syn::LitByteStr::new(value, proc_macro2::Span::call_site());
        let input = bytes(&case.frame);
        let expected = bytes(&case.expected);
        let (helper, arity) = (case.helper, case.arity);
        quote!((#input, #helper, #arity, #expected))
    });
    rust.items.push(parse_quote! {
        fn main() {
            let controls: &[(&[u8], bool, u8, &[u8])] = &[#(#probes),*];
            for &(frame, helper, arity, expected) in controls {
                assert_eq!(guarded_renderer(frame, helper, arity), expected);
                assert_eq!(typed_guarded_renderer(frame, helper, arity).as_deref(), Ok(expected));
                if #validator(frame, arity) {
                    assert_eq!(#renderer(frame, helper, arity), expected);
                }
            }
            for opcode in 0_u8..=255 {
                for operand in 0_u8..=255 {
                    let frame = [b'L', b'S', b'W', 2, opcode, operand, operand, operand, operand];
                    let actual = guarded_renderer(&frame, false, 255);
                    assert_eq!(
                        typed_guarded_renderer(&frame, false, 255).as_deref(),
                        Ok(actual.as_slice())
                    );
                    if #validator(&frame, 255) {
                        assert_eq!(actual, #renderer(&frame, false, 255));
                    }
                }
            }
        }
    });
    let work = tempfile::tempdir().map_err(validation)?;
    let witness = work.path().join("guarded_renderer.rs");
    let binary = work.path().join("guarded_renderer");
    std::fs::write(&witness, rust.to_token_stream().to_string()).map_err(validation)?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let compiled = Command::new(&rustc)
            .args([
                "--edition=2021",
                "--target=x86_64-unknown-linux-gnu",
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
        let executed = Command::new(&binary).output().map_err(validation)?;
        assert!(
            executed.status.success(),
            "{}",
            String::from_utf8_lossy(&executed.stderr)
        );
    }
    println!("guarded renderer candidate {candidate_id}: {} explicit observations and 65,536 native opcode/operand pairs each at O0/O3", cases.len());
    Ok(())
}
