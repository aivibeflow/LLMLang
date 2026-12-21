//! Test-only composition of the validator's ordered ordinary call sites.
//! All native comparisons run on the exact selected checked providers.

#[path = "ordinary_acceptance.rs"]
mod ordinary_acceptance;
#[path = "ordinary_correspondence.rs"]
mod ordinary_correspondence;
#[path = "ordinary_control_coverage.rs"]
mod ordinary_control_coverage;
#[path = "ordinary_header_access.rs"]
mod ordinary_header_access;
#[path = "ordinary_layout_totality.rs"]
mod ordinary_layout_totality;
#[path = "ordinary_named_replay.rs"]
mod ordinary_named_replay;
#[path = "ordinary_named_record.rs"]
mod ordinary_named_record;
#[path = "ordinary_native_assembly.rs"]
pub(crate) mod ordinary_native_assembly;
#[path = "ordinary_numeric.rs"]
mod ordinary_numeric;
#[path = "ordinary_prefix_bounds.rs"]
mod ordinary_prefix_bounds;
#[path = "ordinary_record_access.rs"]
mod ordinary_record_access;
#[path = "ordinary_verification_receipt.rs"]
mod ordinary_verification_receipt;

use super::{
    candidate_item, check_calls, check_calls_with_propagation, lower_providers,
    resolve_providers, source_reference,
};
use crate::{
    callable_source::{project_named_byte_body, validator_native_comparison::emit_validator},
    hash, native,
    scalar_source::canonical_ast_tests::{run_with_calls, InterfaceCalls},
    unified_source, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{
            checked_calls,
            scalar_facts::{checked_capacity, checked_stride},
        },
        AstEnvelope, DirectCall, DirectCallSignature, Expression, ScalarBody, Statement,
        AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT,
    },
    named_function_text::NamedFunctionText,
    FunctionSignature,
};
use quote::ToTokens;
use serde_json::{json, Value};
use std::{collections::BTreeMap, fmt::Write, process::Command};
use syn::{parse_quote, visit_mut::VisitMut, Block, Expr, Ident, ItemFn, Stmt};

fn same(actual: &Stmt, expected: &Stmt) -> bool {
    actual.to_token_stream().to_string() == expected.to_token_stream().to_string()
}

fn two_capacity_calls(block: &Block) -> Result<[Expr; 2]> {
    let Some(Stmt::Expr(Expr::Match(branch), None)) = block.stmts.get(3) else {
        return Err(validation("missing original eager capacity tuple"));
    };
    let Expr::Tuple(tuple) = branch.expr.as_ref() else {
        return Err(validation("missing original eager capacity calls"));
    };
    tuple
        .elems
        .iter()
        .cloned()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| validation("changed original capacity call count"))
}

fn capacity_only(mut block: Block) -> Result<Block> {
    let [first, second] = two_capacity_calls(&block)?;
    let steps: [Stmt; 4] = [
        parse_quote!(let minimum = #first;),
        parse_quote!(let maximum = #second;),
        parse_quote!(if minimum != 1_i32 {
            return false;
        }),
        parse_quote!(if maximum != 1_i32 {
            return false;
        }),
    ];
    block.stmts.splice(3..4, steps);
    Ok(block)
}

fn record_loop(block: &mut Block) -> Result<&mut syn::ExprWhile> {
    let loops = block
        .stmts
        .iter_mut()
        .filter_map(|statement| match statement {
            Stmt::Expr(Expr::While(loop_), None) => Some(loop_),
            _ => None,
        })
        .collect::<Vec<_>>();
    let Some([record]): Option<[_; 1]> = loops.try_into().ok() else {
        return Err(validation(
            "expected exactly one top-level validator record loop",
        ));
    };
    Ok(record)
}

fn compose(mut capacity: Block) -> Result<Block> {
    let record = record_loop(&mut capacity)?;
    let steps = &mut record.body.stmts;
    let [Stmt::Local(offset), Stmt::Local(selected), _, _, ..] = steps.as_slice() else {
        return Err(validation("missing archive stride and signed reader"));
    };
    let Some(Expr::Match(stride)) = offset.init.as_ref().map(|init| init.expr.as_ref()) else {
        return Err(validation("missing original checked stride result"));
    };
    let Some(Expr::Call(read)) = selected.init.as_ref().map(|init| init.expr.as_ref()) else {
        return Err(validation("missing original borrowed reader"));
    };
    let stride = &stride.expr;
    let mut read = read.clone();
    let argument = read
        .args
        .last_mut()
        .ok_or_else(|| validation("missing original signed reader offset"))?;
    let original: Expr = parse_quote!(offset as I32);
    if argument.to_token_stream().to_string() != original.to_token_stream().to_string() {
        return Err(validation("changed original signed reader operand"));
    }
    *argument = parse_quote!(signed);
    let ordinary: [Stmt; 4] = [
        parse_quote!(let signed = #stride;),
        parse_quote!(if signed < 0_i32 {
            return false;
        }),
        parse_quote!(let offset = signed as USize;),
        parse_quote!(let selected = #read;),
    ];
    steps.splice(..2, ordinary);
    Ok(capacity)
}

/// Put the existing same-binding narrowing guard immediately before the cast.
/// Layout bounds the original record index below 256 on every reached record.
fn with_guarded_ordinal(mut ordinary: Block) -> Result<Block> {
    let steps = &mut record_loop(&mut ordinary)?.body.stmts;
    let Some(Stmt::Local(binding)) = steps.first_mut() else {
        return Err(validation("missing ordinary stride binding"));
    };
    let Some(Expr::Call(call)) = binding.init.as_mut().map(|init| init.expr.as_mut()) else {
        return Err(validation("missing ordinary stride call"));
    };
    let Some(ordinal) = call.args.last_mut() else {
        return Err(validation("missing ordinary stride index"));
    };
    let expected: Expr = parse_quote!(index as I32);
    if ordinal.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("changed ordinary stride index"));
    }
    *ordinal = parse_quote!(signed_ordinal);
    let guard: [Stmt; 3] = [
        parse_quote!(let ordinal = index;),
        parse_quote!(if ordinal > 2_147_483_647 {
            return false;
        }),
        parse_quote!(let signed_ordinal = ordinal as I32;),
    ];
    steps.splice(..0, guard);
    Ok(ordinary)
}

/// Independently verify both provider argument sequences and guard placement
/// after the named source has been formatted and parsed again.
fn check_composed_shape(block: &Block, sites: &[DirectCall; 5]) -> Result<()> {
    let fail = || validation("ordinary validator call order, operands or guards changed");
    let contract = &sites[0].required_contract_hash;
    let capacity = &sites[0].impl_hash;
    let stride = &sites[3].impl_hash;
    let reader = &sites[4].impl_hash;
    let expected: [Stmt; 4] = [
        parse_quote!(let minimum = call(#capacity, #contract, 9_i32, size);),
        parse_quote!(let maximum = call(#capacity, #contract, size, 1284_i32);),
        parse_quote!(if minimum != 1_i32 {
            return false;
        }),
        parse_quote!(if maximum != 1_i32 {
            return false;
        }),
    ];
    let capacity = block.stmts.get(3..7).ok_or_else(fail)?;
    if !capacity
        .iter()
        .zip(&expected)
        .all(|(left, right)| same(left, right))
    {
        return Err(fail());
    }
    let mut original = block.clone();
    let record = record_loop(&mut original)?;
    let expected: [Stmt; 6] = [
        parse_quote!(let signed = call(#stride, #contract, index as I32);),
        parse_quote!(if signed < 0_i32 {
            return false;
        }),
        parse_quote!(let offset = signed as USize;),
        parse_quote!(let selected = call(#reader, #contract, input, signed);),
        parse_quote!(if selected < 0 {
            return false;
        }),
        parse_quote!(let opcode = selected as U8;),
    ];
    let prefix = record.body.stmts.get(..6).ok_or_else(fail)?;
    if !prefix
        .iter()
        .zip(&expected)
        .all(|(left, right)| same(left, right))
    {
        return Err(fail());
    }
    Ok(())
}

/// The archive adapter retains the three checked outcomes. In the ordinary
/// source, those sites consume plain I32 values. Add the native checked ABI
/// propagation only to the three new value calls.
fn ordinary_item(
    source: &str,
    name: &Ident,
    sites: &[DirectCall; 5],
    symbols: &[Ident; 4],
) -> Result<ItemFn> {
    struct PlainCalls<'a> {
        symbols: &'a [Ident; 4],
        sites: Vec<usize>,
    }
    impl VisitMut for PlainCalls<'_> {
        fn visit_expr_mut(&mut self, expression: &mut Expr) {
            syn::visit_mut::visit_expr_mut(self, expression);
            let Expr::Call(call) = expression else {
                return;
            };
            let Expr::Path(path) = call.func.as_ref() else {
                return;
            };
            let Some(index) = [0, 2]
                .into_iter()
                .find(|&index| path.path.is_ident(&self.symbols[index]))
            else {
                return;
            };
            self.sites.push(index);
            *expression = parse_quote!((#call?));
        }
    }
    let mut item = source_reference(source, name, sites, symbols)?;
    check_calls(&item, symbols)?;
    let mut visitor = PlainCalls {
        symbols,
        sites: Vec::new(),
    };
    visitor.visit_item_fn_mut(&mut item);
    if visitor.sites != [0, 0, 2] {
        return Err(validation(
            "changed ordinary validator checked ABI adaptations",
        ));
    }
    check_calls_with_propagation(&item, symbols, [true; 5])?;
    Ok(item)
}

fn typed_sites(value: &Value, sites: &mut Vec<(DirectCall, DirectCallSignature)>) -> Result<()> {
    match value {
        Value::Object(fields) => {
            if value["kind"] == "direct_call" {
                sites.push((
                    serde_json::from_value(value["reference"].clone())?,
                    serde_json::from_value(value["signature"].clone())?,
                ));
            }
            for child in fields.values() {
                typed_sites(child, sites)?;
            }
        }
        Value::Array(items) => {
            for item in items {
                typed_sites(item, sites)?;
            }
        }
        _ => {}
    }
    Ok(())
}

struct ExactProviders(BTreeMap<String, ScalarBody>);

impl ExactProviders {
    fn evaluate(&self, reference: &DirectCall, arguments: &[Value]) -> Value {
        assert_eq!(reference.required_contract_hash, BOOTSTRAP_LENGTH_CONTRACT);
        let provider = &self.0[&reference.impl_hash];
        assert_eq!(provider.parameters.len(), arguments.len());
        let bindings = arguments
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, value)| (index as u32, value))
            .collect();
        run_with_calls(&provider.statements, bindings, self)
            .0
            .unwrap()
    }
}

impl InterfaceCalls for ExactProviders {
    fn resolve(&self, implementation: &str) -> Option<(&[Statement], usize)> {
        let body = self.0.get(implementation)?;
        Some((&body.statements, body.parameters.len()))
    }

    fn checked_call(&self, reference: &DirectCall, operands: &[Value]) -> Value {
        json!({"ok": self.evaluate(reference, operands)})
    }

    fn borrowed_call(&self, reference: &DirectCall, operands: &[Value]) -> Value {
        self.evaluate(reference, operands)
    }
}

fn observe_records(
    body: &ScalarBody,
    state: &llmlang_spg::canonical_ast::frame_validator::state::LoopState,
    providers: &ExactProviders,
    frame: &[u8],
    arity: u8,
) -> (bool, Vec<ordinary_acceptance::Snapshot>) {
    let [entries @ .., Statement::While { body: loop_body, .. }, exit] = body.statements.as_slice()
    else { panic!("expected the checked record loop"); };
    let local = |statement: &Statement| match statement {
        Statement::Let { id, .. } => *id,
        _ => panic!("expected a checked binding"),
    };
    let start = state.clearing.counter;
    let [end, closer, saw_exit] = [19, 20, 21].map(|i| local(&entries[i]));
    let offset = local(&loop_body[5]);
    let opcode = local(&loop_body[8]);
    let index = state.record.counter;
    let read = |state: &BTreeMap<u32, Value>, id| state[&id].as_u64().unwrap() as usize;
    let snapshot = |locals: &BTreeMap<u32, Value>| {
        let ordinal = read(locals, index);
        let kinds = locals[&state.arrays[0].binding].as_array().unwrap();
        let writable = locals[&state.arrays[1].binding].as_array().unwrap();
        assert!(kinds[ordinal..].iter().all(|cell| cell == &json!(0)));
        assert!(writable[ordinal..].iter().all(|cell| cell == &json!(false)));
        let visible = kinds[..ordinal].iter().zip(writable).map(|(kind, writable)| {
            let kind = kind.as_u64().unwrap() as u8;
            (kind != 0).then(|| (kind, writable.as_bool().unwrap()))
        }).collect();
        let scope = (read(locals, end) != 0).then(|| {
            let tag = read(locals, closer) as u8;
            (read(locals, start) - 1, read(locals, end) - 1, tag,
                tag == b'e' && locals[&saw_exit].as_bool().unwrap())
        });
        ordinary_acceptance::Snapshot { count: read(locals, state.record.bound), visible, scope }
    };

    let (result, mut locals) = run_with_calls(
        entries, BTreeMap::from([(0, json!(frame)), (1, json!(arity))]), providers,
    );
    if let Some(value) = result {
        return (value.as_bool().unwrap(), Vec::new());
    }
    let mut trace = vec![snapshot(&locals)];
    let count = read(&locals, state.record.bound);
    let live = locals.keys().copied().collect::<std::collections::BTreeSet<_>>();
    for ordinal in 0..count {
        assert_eq!(read(&locals, index), ordinal);
        let (result, next) = run_with_calls(loop_body, locals, providers);
        if let Some(value) = result {
            return (value.as_bool().unwrap(), trace);
        }
        assert_eq!(read(&next, offset), 4 + 5 * ordinal);
        assert_eq!(read(&next, opcode), usize::from(frame[4 + 5 * ordinal]));
        locals = next.into_iter().filter(|(id, _)| live.contains(id) || *id >= 1 << 31).collect();
        trace.push(snapshot(&locals));
    }
    let (result, _) = run_with_calls(std::slice::from_ref(exit), locals, providers);
    (result.and_then(|value| value.as_bool()).expect("validator Boolean result"), trace)
}

pub(crate) fn check_controls(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
    cases: &[(Vec<u8>, u8, bool)],
) -> Result<()> {
    let baseline: Block = syn::parse_str(source).map_err(validation)?;
    let project = |source: &Block| project_named_byte_body(package, signature.clone(), source);
    let original = project(&baseline)?;
    let sites = checked_calls(&original).map_err(validation)?;
    let providers = resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, &sites)?;
    let [capacity, _, stride, _] = &providers;
    let body = |key: &str| -> Result<_> {
        Ok(unified_source::decode_row(package, &package.tables["functions"][key])?.body)
    };
    let capacity_fact = checked_capacity(&body(&capacity.callee_impl_hash)?).map_err(validation)?;
    let stride_fact = checked_stride(&body(&stride.callee_impl_hash)?).map_err(validation)?;
    // These providers cannot return a checked arithmetic error. A changed
    // provider would invalidate dropping the archive's checked-result joins.
    assert!(!capacity_fact.arithmetic_can_fail && !stride_fact.arithmetic_can_fail);

    let capacity = capacity_only(baseline)?;
    let capacity_projected = project(&capacity)?;
    assert_ne!(
        capacity_projected.body_hash().map_err(validation)?,
        original.body_hash().map_err(validation)?
    );
    for (statement, site) in capacity_projected.statements[3..5].iter().zip(&sites[..2]) {
        assert!(
            matches!(statement, Statement::Let { initializer: Expression::DirectCall {
            reference, signature: DirectCallSignature::Scalar(_), .. }, .. } if reference == site)
        );
    }
    let ordinary = compose(capacity)?;
    let named =
        NamedFunctionText::render_frame_validator_candidate(&ordinary).map_err(validation)?;
    let named_syntax = syn::parse_str(&named).map_err(validation)?;
    assert_eq!(
        NamedFunctionText::render_frame_validator_candidate(&named_syntax).map_err(validation)?,
        named
    );
    check_composed_shape(&named_syntax, &sites)?;
    let error = project(&named_syntax)
        .expect_err("ordinary stride call still needs guarded index narrowing");
    assert!(
        error
            .message
            .contains("expression outside the callable-source fragment"),
        "{error:?}"
    );
    let guarded_ordinal = with_guarded_ordinal(named_syntax.clone())?;
    let guarded_named = NamedFunctionText::render_frame_validator_candidate(&guarded_ordinal)
        .map_err(validation)?;
    let guarded_ordinal = syn::parse_str(&guarded_named).map_err(validation)?;
    let correspondence = ordinary_correspondence::check_controls(source, &guarded_ordinal, signature, package)?;
    crate::frame_validator::ordinary_vir_preflight::check_controls(package, signature, &guarded_named);
    let reauthored = project(&guarded_ordinal)?;
    let length = crate::sequence_proof::validator_length::check_controls(&reauthored, package)?;
    let header = ordinary_header_access::check_controls(&reauthored, &sites, package, &length)?;
    let layout_totality = ordinary_layout_totality::check(package, &providers)?;
    let prefix = ordinary_prefix_bounds::check_controls(&reauthored, &sites, package, &header, &layout_totality)?;
    let record = ordinary_record_access::check_controls(&original, &reauthored, &prefix)?;
    let numeric = ordinary_numeric::check_controls(&original, &reauthored, &header.query, &prefix)?;
    let control = ordinary_control_coverage::check(
        &reauthored,
        &prefix,
        ordinary_control_coverage::Queries {
            correspondence: &correspondence,
            header: &header.query,
            prefix: &prefix.query_hash,
            record_and_tail: record.bounds(),
            block_state: record.state(),
            dispatch: record.dispatch(),
            numeric: &numeric,
            layout_source_totality: &layout_totality.query,
        },
        (&record, &layout_totality),
        &sites,
        package,
        &providers,
    )?;
    let reauthored_hash = reauthored.body_hash().map_err(validation)?;
    assert_ne!(reauthored_hash, original.body_hash().map_err(validation)?);
    let envelope = AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: reauthored.clone(),
    };
    ordinary_named_replay::check(&guarded_named, signature, &envelope, package, &providers)?;
    let staged = ordinary_named_record::check(&guarded_named, signature, &envelope, package, &providers)?;
    let staged_subject = ordinary_verification_receipt::check_staged(&staged, signature, package, &providers)?;
    let assembled = ordinary_native_assembly::check(
        package, signature, &envelope, &guarded_named, &sites, &providers, cases,
    )?;
    ordinary_verification_receipt::check(&staged_subject, &staged, signature, &control, &assembled, package, &providers)?;
    assert!(
        NamedFunctionText::from_typed_compound(&guarded_named, signature, &envelope)
            .map_err(validation)?
            .is_none()
    );
    assert_eq!(
        llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?,
        llmlang_spg::canonical_ast::frame_validator::SIGNATURE,
    );
    let storage_error = crate::frame_validator::require_whole_body_verification(
        package,
        signature,
        &guarded_named,
        BOOTSTRAP_LENGTH_CONTRACT,
        ("", ""),
    )
    .expect_err("the ordinary candidate must not stage through the prior validator gate");
    assert!(
        storage_error
            .message
            .contains("frame validator requires its exact canonical body"),
        "{storage_error:?}"
    );

    // Adjust the typed bound after source recovery. The result is still a
    // valid USize constant, but can no longer justify the same I32 cast.
    let mut forged = reauthored.clone();
    let loop_body = forged
        .statements
        .iter_mut()
        .find_map(|statement| match statement {
            Statement::While { body, .. } => Some(body),
            _ => None,
        })
        .expect("the exact top-level record loop");
    let Statement::If {
        condition: Expression::Compare { right, .. },
        ..
    } = &mut loop_body[1]
    else {
        panic!("expected the typed ordinal guard");
    };
    let Expression::Integer { value, .. } = right.as_mut() else {
        panic!("expected the typed ordinal ceiling");
    };
    assert_eq!(value, "2147483647");
    *value = "2147483648".into();
    let stale_guard_error = forged
        .validate()
        .expect_err("a re-keyed typed body must still have the exact ordinal guard");
    assert!(
        stale_guard_error
            .to_string()
            .contains("signed byte opcode narrowing requires its exact guarded read sequence"),
        "{stale_guard_error:?}"
    );

    let mut actual_sites = Vec::new();
    typed_sites(&serde_json::to_value(&reauthored)?, &mut actual_sites)?;
    assert_eq!(
        actual_sites
            .iter()
            .map(|(site, _)| site)
            .collect::<Vec<_>>(),
        sites.iter().collect::<Vec<_>>()
    );
    assert!(matches!(
        actual_sites.as_slice(),
        [
            (_, DirectCallSignature::Scalar(_)),
            (_, DirectCallSignature::Scalar(_)),
            (_, DirectCallSignature::Borrowed { .. }),
            (_, DirectCallSignature::Scalar(_)),
            (_, DirectCallSignature::Borrowed { .. }),
        ]
    ));
    let selected = ExactProviders(
        providers
            .iter()
            .map(|provider| {
                Ok((
                    provider.callee_impl_hash.clone(),
                    body(&provider.callee_impl_hash)?,
                ))
            })
            .collect::<Result<_>>()?,
    );
    for (frame, arity, accepted) in cases {
        let (actual, _) = run_with_calls(
            &reauthored.statements,
            BTreeMap::from([(0, json!(frame)), (1, json!(arity))]),
            &selected,
        );
        assert_eq!(actual, Some(json!(accepted)));
    }

    let state = llmlang_spg::canonical_ast::frame_validator::state::project_loop_state(&reauthored)
        .map_err(validation)?;
    ordinary_acceptance::check(|frame, arity| observe_records(&reauthored, &state, &selected, frame, arity));

    let mut reordered = named_syntax.clone();
    reordered.stmts.swap(4, 5);
    assert!(check_composed_shape(&reordered, &sites).is_err());
    let mut skipped = named_syntax.clone();
    record_loop(&mut skipped)?.body.stmts.remove(1);
    assert!(check_composed_shape(&skipped, &sites).is_err());
    let mut changed_offset = named_syntax.clone();
    let [.., Stmt::Local(selected)] = &mut record_loop(&mut changed_offset)?.body.stmts[..4] else {
        panic!("ordinary reader binding");
    };
    let Expr::Call(reader) = selected.init.as_mut().unwrap().expr.as_mut() else {
        panic!("ordinary reader call");
    };
    *reader.args.last_mut().unwrap() = parse_quote!(index);
    assert!(check_composed_shape(&changed_offset, &sites).is_err());

    let mut output = lower_providers(package, &providers)?;
    let symbols = providers
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    let reference = source_reference(
        source,
        &parse_quote!(check_archive_validator),
        &sites,
        &symbols,
    )?;
    check_calls(&reference, &symbols)?;
    let candidate = ordinary_item(
        &named,
        &parse_quote!(check_ordinary_validator),
        &sites,
        &symbols,
    )?;
    let guarded_candidate = ordinary_item(
        &guarded_named,
        &parse_quote!(check_guarded_ordinal_validator),
        &sites,
        &symbols,
    )?;
    let emitted = emit_validator(&reauthored)?;
    let emitted_name = parse_quote!(check_typed_ordinary_validator);
    let typed_item = candidate_item(&emitted, &emitted_name, &symbols)?;
    check_calls_with_propagation(&typed_item, &symbols, [true; 5])?;
    let mut swapped = symbols.clone();
    swapped.swap(0, 2);
    let wrong_item = candidate_item(&emitted, &emitted_name, &swapped)?;
    assert!(check_calls_with_propagation(&wrong_item, &symbols, [true; 5]).is_err());
    let selected_source = hash(&output.source)?;
    let translation = syn::parse_file(&output.source).map_err(validation)?;
    let provider_rust = super::provider_native_correspondence::check(
        &translation, &output.source, &symbols, package, &providers
    )?;
    super::provider_native_correspondence::reject_mutations(&translation, &symbols)?;
    println!("Exact linked validator provider Rust {provider_rust}");
    let query = hash(&(
        "llmlang-ordinary-validator-source-comparison/v3",
        native::LINUX_X86_64,
        original.body_hash().map_err(validation)?,
        &reauthored_hash,
        &named,
        &guarded_named,
        &sites,
        selected_source,
        provider_rust,
        reference.to_token_stream().to_string(),
        candidate.to_token_stream().to_string(),
        guarded_candidate.to_token_stream().to_string(),
        &emitted,
        typed_item.to_token_stream().to_string(),
        cases,
    ))?;
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        output.executable = true;
        writeln!(
            output.source,
            "\ntype U8 = u8;\ntype USize = usize;\n{}\n{}\n{}\n{}\nfn main() {{",
            reference.to_token_stream(),
            candidate.to_token_stream(),
            guarded_candidate.to_token_stream(),
            typed_item.to_token_stream()
        )
        .unwrap();
        for (frame, arity, accepted) in cases {
            writeln!(output.source, "assert_eq!(check_archive_validator(&{frame:?}, {arity}), Ok({accepted}));\nassert_eq!(check_ordinary_validator(&{frame:?}, {arity}), Ok({accepted}));\nassert_eq!(check_guarded_ordinal_validator(&{frame:?}, {arity}), Ok({accepted}));\nassert_eq!(check_typed_ordinary_validator(&{frame:?}, {arity}), Ok({accepted}));").unwrap();
        }
        output.source.push_str("}\n");
        let work = tempfile::tempdir()?;
        for optimized in [false, true] {
            let executable = work.path().join(format!("ordinary-validator-{optimized}"));
            native::compile(
                &output,
                &executable,
                native::LINUX_X86_64,
                false,
                optimized,
                None,
            )?;
            let run = Command::new(executable).output()?;
            assert!(
                run.status.success(),
                "{}",
                String::from_utf8_lossy(&run.stderr)
            );
        }
    }
    let emitted_hash = hash(&emitted)?;
    println!("Exact ordinary validator source comparison {query}, typed BodyHash {reauthored_hash}, typed-emitted Rust {emitted_hash}");
    Ok(())
}
