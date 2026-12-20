//! Test-only ordinary scalar replacements for validator capacity and stride joins.
//!
//! These comparisons use the exact provider no-error facts. Ordinary scalar calls
//! propagate a checked error, so the replacements do not apply to arbitrary providers.

use super::{resolve_providers, Result};
use crate::{
    callable_source::{project_callable_source, project_named_byte_body},
    hash, native, unified_source, validation, Package,
};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{
            checked_calls,
            scalar_facts::{checked_capacity, checked_stride},
        },
        AstEnvelope, Comparison, DirectCall, DirectCallSignature, Expression as E, ScalarBody,
        ScalarCallSignature,
        ScalarType::I32,
        Statement as S, ACTIVE_BOOTSTRAP_CAPACITY, ACTIVE_BOOTSTRAP_STRIDE,
        ARCHIVED_BOOTSTRAP_CAPACITY, AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT,
    },
    named_function_text::NamedFunctionText,
    semantic_identity::SemanticFunction,
    FunctionSignature,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

const CAPACITY_SIGNATURE: &str = "(size: I32) -> Bool";
const STRIDE_SIGNATURE: &str = "(index: I32, expected: I32) -> Bool";
const CONTRACT: &str = BOOTSTRAP_LENGTH_CONTRACT;

fn envelope(body: ScalarBody) -> Result<Value> {
    Ok(serde_json::to_value(AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body,
    })?)
}

fn call(reference: DirectCall, arguments: Vec<E>) -> E {
    E::DirectCall {
        reference,
        signature: DirectCallSignature::from(ScalarCallSignature {
            parameters: vec![I32; arguments.len()],
            result: I32,
        }),
        arguments,
    }
}

fn integer(value: i32) -> E {
    E::Integer {
        ty: I32,
        value: value.to_string(),
    }
}

fn compare(operator: Comparison, left: E, right: E) -> E {
    E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn rejects(statement: &S, condition: E) -> bool {
    matches!(statement, S::If { condition: actual, then_branch, else_branch }
        if *actual == condition && else_branch.is_empty()
            && matches!(then_branch.as_slice(), [S::Return { value: E::Bool { value: false } }]))
}

/// Require the two ordinary calls to execute before either result is tested.
fn capacity_prefix(body: &ScalarBody, reference: &DirectCall) -> Result<()> {
    let expected = [
        call(reference.clone(), vec![integer(9), E::Binding { id: 0 }]),
        call(reference.clone(), vec![E::Binding { id: 0 }, integer(1284)]),
    ];
    let [S::Let {
        id: minimum,
        initializer: first,
        ..
    }, S::Let {
        id: maximum,
        initializer: last,
        ..
    }, first_guard, last_guard, S::Return {
        value: E::Bool { value: true },
    }] = body.statements.as_slice()
    else {
        return Err(validation(
            "ordinary capacity candidate must evaluate both calls before rejection",
        ));
    };
    if [first, last] != [&expected[0], &expected[1]] {
        return Err(validation(
            "ordinary capacity candidate changed exact call order or operands",
        ));
    }
    if !rejects(
        first_guard,
        compare(
            Comparison::NotEqual,
            E::Binding { id: *minimum },
            integer(1),
        ),
    ) || !rejects(
        last_guard,
        compare(
            Comparison::NotEqual,
            E::Binding { id: *maximum },
            integer(1),
        ),
    ) {
        return Err(validation(
            "ordinary capacity candidate changed its required success payloads",
        ));
    }
    Ok(())
}

fn stride_prefix(body: &ScalarBody, reference: &DirectCall) -> Result<()> {
    let bad =
        || validation("ordinary stride candidate changed the exact signed call or sentinel guard");
    let [S::Let {
        id, initializer, ..
    }, guard, S::Return { value }] = body.statements.as_slice()
    else {
        return Err(bad());
    };
    let signed = E::Binding { id: *id };
    if *initializer != call(reference.clone(), vec![E::Binding { id: 0 }])
        || !rejects(guard, compare(Comparison::Less, signed.clone(), integer(0)))
        || *value != compare(Comparison::Equal, signed, E::Binding { id: 1 })
    {
        return Err(bad());
    }
    Ok(())
}

/// Project and round-trip one isolated row using the existing ordinary named scalar profile.
fn stage(package: &mut Package, signature: FunctionSignature, body: ScalarBody) -> Result<String> {
    let signature_hash = package
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    let ast = envelope(body)?;
    let mut candidate =
        SemanticFunction::new(&signature_hash, ast, CONTRACT, "", "").map_err(validation)?;
    let row = candidate.to_row().map_err(validation)?;
    let ir = unified_source::scalar_ir(package, &row)?;
    candidate.named_text = Some(
        NamedFunctionText::from_ordinary_scalar(&ir, &signature, &candidate.canonical_body)
            .map_err(validation)?
            .ok_or_else(|| validation("ordinary validator fragment has no named replay"))?,
    );
    let row = candidate.to_row().map_err(validation)?;
    let implementation = candidate.impl_hash;
    llmlang_spg::unified_record_proto_json(&package.manifest, "functions", &implementation, &row)
        .map_err(validation)?;
    package
        .tables
        .get_mut("functions")
        .expect("fixture function table")
        .insert(implementation.clone(), row);
    Ok(implementation)
}

/// Compare only the two closed scalar sites under their exact provider behavior.
pub(crate) fn check_controls(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
) -> Result<()> {
    let syntax = syn::parse_str(source).map_err(validation)?;
    let original = project_named_byte_body(package, signature.clone(), &syntax)?;
    let original_calls = checked_calls(&original).map_err(validation)?;
    let providers = resolve_providers(package, CONTRACT, &original_calls)?;
    let [capacity, _, stride, _] = providers;

    let check_provider = |implementation: &str| -> Result<ScalarBody> {
        let row = &package.tables["functions"][implementation];
        Ok(serde_json::from_value::<AstEnvelope>(row["canonical_body"].clone())?.body)
    };
    let capacity_fact =
        checked_capacity(&check_provider(&capacity.callee_impl_hash)?).map_err(validation)?;
    let stride_fact =
        checked_stride(&check_provider(&stride.callee_impl_hash)?).map_err(validation)?;
    assert!(!capacity_fact.arithmetic_can_fail && !stride_fact.arithmetic_can_fail);
    assert_eq!(
        (capacity_fact.accepted_result, capacity_fact.rejected_result),
        (1, 0)
    );
    assert_eq!(
        (
            stride_fact.index_min,
            stride_fact.index_max,
            stride_fact.rejected_result
        ),
        (0, 255, -1)
    );

    let capacity_source = format!(
        r#"{{
        let minimum = call("{ACTIVE_BOOTSTRAP_CAPACITY}", "{CONTRACT}", 9i32, size);
        let maximum = call("{ACTIVE_BOOTSTRAP_CAPACITY}", "{CONTRACT}", size, 1284i32);
        if minimum != 1i32 {{ return false; }}
        if maximum != 1i32 {{ return false; }}
        return true;
    }}"#
    );
    let stride_source = format!(
        r#"{{
        let signed = call("{ACTIVE_BOOTSTRAP_STRIDE}", "{CONTRACT}", index);
        if signed < 0i32 {{ return false; }}
        return signed == expected;
    }}"#
    );
    let capacity_signature =
        llmlang_spg::parse_function_signature(&package.manifest, CAPACITY_SIGNATURE)
            .map_err(validation)?;
    let stride_signature =
        llmlang_spg::parse_function_signature(&package.manifest, STRIDE_SIGNATURE)
            .map_err(validation)?;
    let project_capacity =
        |candidate: &str| project_callable_source(package, capacity_signature.clone(), candidate);
    let capacity_body = project_capacity(&capacity_source)?;
    capacity_prefix(&capacity_body, &original_calls[0])?;
    let project_stride =
        |candidate: &str| project_callable_source(package, stride_signature.clone(), candidate);
    let stride_body = project_stride(&stride_source)?;
    stride_prefix(&stride_body, &original_calls[3])?;

    let swapped = capacity_source.replace("9i32, size", "size, 9i32");
    assert_ne!(swapped, capacity_source);
    assert!(capacity_prefix(&project_capacity(&swapped)?, &original_calls[0]).is_err());
    let reordered = capacity_source.replace(
        "let maximum",
        "if minimum != 1i32 { return false; } let maximum",
    );
    assert_ne!(reordered, capacity_source);
    assert!(capacity_prefix(&project_capacity(&reordered)?, &original_calls[0]).is_err());
    let changed_boundary = capacity_source.replace("maximum != 1i32", "maximum != 0i32");
    assert_ne!(changed_boundary, capacity_source);
    assert!(capacity_prefix(&project_capacity(&changed_boundary)?, &original_calls[0]).is_err());
    let changed_sentinel = stride_source.replace("signed < 0i32", "signed < 5i32");
    assert_ne!(changed_sentinel, stride_source);
    assert!(stride_prefix(&project_stride(&changed_sentinel)?, &original_calls[3]).is_err());
    assert!(project_capacity(
        &capacity_source.replace(ACTIVE_BOOTSTRAP_CAPACITY, ARCHIVED_BOOTSTRAP_CAPACITY)
    )
    .is_err());
    let mut stale = package.clone();
    stale
        .tables
        .get_mut("functions")
        .expect("fixture function table")
        .get_mut(ACTIVE_BOOTSTRAP_STRIDE)
        .expect("active stride")["body_hash"] = json!("f0".repeat(32));
    assert!(resolve_providers(&stale, CONTRACT, &original_calls).is_err());

    let mut scratch = package.clone();
    let capacity_body_hash = capacity_body.body_hash().map_err(validation)?;
    let stride_body_hash = stride_body.body_hash().map_err(validation)?;
    let capacity_id = stage(&mut scratch, capacity_signature, capacity_body)?;
    let stride_id = stage(&mut scratch, stride_signature, stride_body)?;
    let roots = BTreeMap::from([
        (
            "ordinary_join_comparison.capacity".into(),
            capacity_id.clone(),
        ),
        ("ordinary_join_comparison.stride".into(), stride_id.clone()),
    ]);
    let catalog = Arc::new(native::Catalog::new());
    let interfaces = [
        &capacity_id,
        &stride_id,
        &capacity.callee_impl_hash,
        &stride.callee_impl_hash,
    ]
    .into_iter()
    .map(|key| (key.clone(), catalog.clone()))
    .collect();
    let bindings = native::CallBindings {
        interfaces,
        ..Default::default()
    };
    let mut output = native::lower(
        "ordinary_join_comparison",
        &scratch,
        &roots,
        &bindings,
        &BTreeMap::new(),
        native::LINUX_X86_64,
        None,
        None,
        None,
    )?;
    if output.calls.get(&capacity_id) != Some(&BTreeSet::from([capacity.clone()]))
        || output.calls.get(&stride_id) != Some(&BTreeSet::from([stride.clone()]))
    {
        return Err(validation(
            "ordinary validator fragments lowered a different call closure",
        ));
    }
    let identity = hash(&(
        "llmlang-validator-ordinary-joins/v1",
        &package.manifest,
        original.body_hash().map_err(validation)?,
        &original_calls,
        capacity_fact,
        stride_fact,
        capacity_source,
        stride_source,
        capacity_body_hash,
        stride_body_hash,
        &output.calls,
        &output.source,
    ))?;

    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        use quote::quote;
        use std::process::Command;

        let capacity = native::source_symbol(&capacity_id);
        let stride = native::source_symbol(&stride_id);
        output.source.push_str(
            &quote! {
                fn main() {
                    for size in [i32::MIN, -1, i32::MAX].into_iter().chain(0..=1286) {
                        assert_eq!(#capacity(size), Ok((9..=1284).contains(&size)));
                    }
                    for index in [i32::MIN, -1, 256, i32::MAX].into_iter().chain(0..=255) {
                        if (0..=255).contains(&index) {
                            let expected = (4i64 + i64::from(index) * 5) as i32;
                            assert_eq!(#stride(index, expected), Ok(true));
                            assert_eq!(#stride(index, expected + 1), Ok(false));
                        } else {
                            assert_eq!(#stride(index, -1), Ok(false));
                        }
                    }
                }
            }
            .to_string(),
        );
        output.executable = true;
        let directory = tempfile::tempdir()?;
        for optimize in [false, true] {
            let executable = directory.path().join(format!("ordinary-joins-{optimize}"));
            native::compile(
                &output,
                &executable,
                native::LINUX_X86_64,
                false,
                optimize,
                None,
            )?;
            let result = Command::new(executable).output()?;
            if !result.status.success() {
                return Err(validation(format!(
                    "ordinary validator join native comparison failed: {}",
                    String::from_utf8_lossy(&result.stderr)
                )));
            }
        }
    }
    println!("Exact ordinary scalar join comparison {identity} (only exact no-error providers)");
    Ok(())
}
