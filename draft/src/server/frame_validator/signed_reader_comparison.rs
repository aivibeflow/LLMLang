//! Test-only correspondence for the validator's stride and signed read.
//!
//! The provider checks establish canonical source facts. The fragment and
//! boundary replay exercise the argument transport and widened offset; they
//! do not establish ordinary storage, native lowering or opcode admission.

use super::{resolve_providers, Result};
use crate::{
    callable_source::project_named_byte_body,
    scalar_source::canonical_ast_tests::{evaluate, run_with_calls, InterfaceCalls},
    unified_source, validation, Package,
};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{
            checked_calls,
            layout_facts::checked_layout,
            memory::{AccessKind, Extent, Index},
            path_facts::checked_memory_paths,
            reader_facts::checked_reader,
            scalar_facts::checked_stride,
        },
        parse_body_type_annotation, BodyType, Comparison, ConversionMode, DirectCall,
        DirectCallSignature, Expression as E, ScalarBody, ScalarCallSignature,
        ScalarType::{Usize, I32},
        Statement as S, ACTIVE_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_STRIDE,
        BOOTSTRAP_LENGTH_CONTRACT,
    },
    FunctionSignature,
};
use serde_json::{json, Value};
use std::{cell::RefCell, collections::BTreeMap};

const CONTRACT: &str = BOOTSTRAP_LENGTH_CONTRACT;
const SIGNATURE: &str = "(input: ByteSlice, index: I32) -> I32";

fn binding(id: u32) -> E {
    E::Binding { id }
}

fn integer(value: &str) -> E {
    E::Integer {
        ty: I32,
        value: value.into(),
    }
}

/// Match the early sentinel guard and ensure its local dominates subsequent uses.
fn rejects(statement: &S, id: u32) -> bool {
    matches!(statement, S::If { condition, then_branch, else_branch }
        if *condition == (E::Compare {
            operator: Comparison::Less,
            left: Box::new(binding(id)),
            right: Box::new(integer("0")),
        }) && then_branch.as_slice() == [S::Return { value: integer("-1") }]
            && else_branch.is_empty())
}

/// Recover the signed and widened locals from the independently projected fragment.
fn prefix(body: &ScalarBody, stride: &DirectCall, reader: &DirectCall) -> Result<(u32, u32)> {
    let mismatch = || {
        validation(
            "signed-reader fragment must preserve the stride binding and both sentinel guards",
        )
    };
    let [S::Let {
        id: signed,
        ty: signed_ty,
        initializer: stride_call,
    }, stride_guard, S::Let {
        id: wide,
        ty: wide_ty,
        initializer: widen,
    }, S::Let {
        id: selected,
        ty: selected_ty,
        initializer: read_call,
    }, reader_guard, S::Return { value }] = body.statements.as_slice()
    else {
        return Err(mismatch());
    };
    let i32_ty = BodyType::Scalar(I32);
    let shared = parse_body_type_annotation("ByteSlice").map_err(validation)?;
    let expected_stride = E::DirectCall {
        reference: stride.clone(),
        signature: ScalarCallSignature {
            parameters: vec![I32],
            result: I32,
        }
        .into(),
        arguments: vec![binding(1)],
    };
    let expected_widen = E::IntegerConversion {
        source: I32,
        target: Usize,
        mode: ConversionMode::Proof,
        operand: Box::new(binding(*signed)),
    };
    let expected_reader = E::DirectCall {
        reference: reader.clone(),
        signature: DirectCallSignature::borrowed(vec![shared, i32_ty.clone()], i32_ty.clone())
            .map_err(validation)?,
        arguments: vec![binding(0), binding(*signed)],
    };
    if *signed_ty != i32_ty
        || *wide_ty != BodyType::Scalar(Usize)
        || *selected_ty != i32_ty
        || *stride_call != expected_stride
        || !rejects(stride_guard, *signed)
        || *widen != expected_widen
        || *read_call != expected_reader
        || !rejects(reader_guard, *selected)
        || *value != binding(*selected)
    {
        return Err(mismatch());
    }
    Ok((*signed, *wide))
}

/// Check the operand window against the exact layout, both index widths and the old path.
fn check_operand_window(
    length: u64,
    index: i32,
    deltas: &[u64],
    base: i32,
    stride: i32,
) -> Option<()> {
    let old_offset = u64::try_from(index).ok()?.checked_mul(5)?.checked_add(4)?;
    let signed_offset = index.checked_mul(stride)?.checked_add(base)?;
    let wide = u64::try_from(signed_offset).ok()?;
    if wide != old_offset || i32::try_from(old_offset).ok()? != signed_offset || wide >= length {
        return None;
    }
    for &delta in deltas {
        let address = wide.checked_add(delta)?;
        let same = signed_offset.checked_add(i32::try_from(delta).ok()?)?;
        if address >= length || address != u64::try_from(same).ok()? {
            return None;
        }
    }
    Some(())
}

struct Reader<'a> {
    reference: &'a DirectCall,
    observed: RefCell<Vec<i32>>,
}

impl InterfaceCalls for Reader<'_> {
    fn resolve(&self, _implementation: &str) -> Option<(&[S], usize)> {
        None
    }

    fn borrowed_call(&self, reference: &DirectCall, arguments: &[Value]) -> Value {
        assert_eq!(reference, self.reference);
        let [input, offset] = arguments else {
            panic!("expected exactly one shared input and one I32 offset")
        };
        let offset = i32::try_from(offset.as_i64().unwrap()).unwrap();
        self.observed.borrow_mut().push(offset);
        let bytes = input.as_array().unwrap();
        usize::try_from(offset)
            .ok()
            .and_then(|offset| bytes.get(offset))
            .cloned()
            .unwrap_or_else(|| json!(-1))
    }
}

/// Replay the exact comparison providers, the replacement prefix and independent controls.
pub(crate) fn check_controls(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
) -> Result<()> {
    let syntax = syn::parse_str(source).map_err(validation)?;
    let original = project_named_byte_body(package, signature.clone(), &syntax)?;
    let calls = checked_calls(&original).map_err(validation)?;
    let [_, layout, stride, reader] = resolve_providers(package, CONTRACT, &calls)?;
    let load = |key: &str| -> Result<ScalarBody> {
        Ok(unified_source::decode_row(package, &package.tables["functions"][key])?.body)
    };
    let stride_body = load(&stride.callee_impl_hash)?;
    let stride_fact = checked_stride(&stride_body).map_err(validation)?;
    let reader_fact = checked_reader(&load(&reader.callee_impl_hash)?).map_err(validation)?;
    checked_layout(&load(&layout.callee_impl_hash)?)
        .map_err(validation)?
        .check_leaf_ranges(&stride_fact, &reader_fact)
        .map_err(validation)?;

    let fragment = format!(
        r#"{{
        let signed = call("{ACTIVE_BOOTSTRAP_STRIDE}", "{CONTRACT}", index);
        if signed < 0i32 {{ return -1i32; }}
        let wide = signed as USize;
        let selected = call("{ACTIVE_BOOTSTRAP_SIGNED_READ}", "{CONTRACT}", input, signed);
        if selected < 0i32 {{ return -1i32; }}
        return selected;
    }}"#
    );
    let nominal =
        llmlang_spg::parse_function_signature(&package.manifest, SIGNATURE).map_err(validation)?;
    let project = |source: &str| -> Result<ScalarBody> {
        project_named_byte_body(
            package,
            nominal.clone(),
            &syn::parse_str(source).map_err(validation)?,
        )
    };
    let body = project(&fragment)?;
    let (signed, wide) = prefix(&body, &calls[3], &calls[4])?;
    for (old, new) in [
        ("input, signed", "input, index"),
        ("signed < 0i32", "signed < 1i32"),
        ("selected < 0i32", "selected < 1i32"),
        ("return selected", "return signed"),
        ("signed as USize", "index as USize"),
        ("input, signed", "input, wide"),
    ] {
        let changed = fragment.replace(old, new);
        assert_ne!(changed, fragment);
        assert!(project(&changed)
            .and_then(|body| prefix(&body, &calls[3], &calls[4]))
            .is_err());
    }

    let (accesses, _) = checked_memory_paths(&original).map_err(validation)?;
    let mut deltas: Vec<_> = accesses
        .iter()
        .filter_map(|site| match (site.kind, site.extent, site.index) {
            (AccessKind::Read, Extent::Input, Index::Operand(delta)) => Some(delta),
            _ => None,
        })
        .collect();
    deltas.sort_unstable();
    assert_eq!(deltas, [1, 2, 3, 4]);
    let base = stride_fact.base;
    let stride = stride_fact.stride;
    for count in 1..=stride_fact.index_max + 1 {
        let length = u64::try_from(base + stride * count).unwrap();
        for index in 0..count {
            assert!(check_operand_window(length, index, &deltas, base, stride).is_some());
        }
        assert!(check_operand_window(length - 1, count - 1, &deltas, base, stride).is_none());
        assert!(check_operand_window(length, count - 1, &[1, 2, 3, 5], base, stride).is_none());
        assert!(check_operand_window(length, count, &deltas, base, stride).is_none());
    }
    assert!(check_operand_window(1284, 1, &deltas, base, stride - 1).is_none());

    // The independent evaluator does not execute ordinary direct-call nodes.
    // The typed prefix check names the exact stride provider, so evaluate that
    // provider body and supply its result to the remaining verified statements.
    for (index, length, expected_offset, byte, expected) in [
        (i32::MIN, 9, -1, 255, -1),
        (-1, 9, -1, 255, -1),
        (0, 0, 4, 255, -1),
        (0, 4, 4, 255, -1),
        (0, 5, 4, 0, 0),
        (0, 9, 4, 127, 127),
        (1, 14, 9, 128, 128),
        (255, 1279, 1279, 255, -1),
        (255, 1284, 1279, 255, 255),
        (256, 1284, -1, 255, -1),
        (i32::MAX, 1284, -1, 255, -1),
    ] {
        let offset = evaluate(&stride_body.statements, BTreeMap::from([(0, json!(index))]));
        assert_eq!(offset, Some(json!(expected_offset)));
        let mut input = vec![0x3a; length];
        if let Some(slot) = usize::try_from(expected_offset)
            .ok()
            .and_then(|offset| input.get_mut(offset))
        {
            *slot = byte;
        }
        let reader = Reader {
            reference: &calls[4],
            observed: RefCell::default(),
        };
        let (value, bindings) = run_with_calls(
            &body.statements[1..],
            BTreeMap::from([(0, json!(input)), (signed, offset.unwrap())]),
            &reader,
        );
        assert_eq!(value, Some(json!(expected)));
        if expected_offset < 0 {
            assert!(reader.observed.into_inner().is_empty());
            assert!(!bindings.contains_key(&wide));
        } else {
            assert_eq!(reader.observed.into_inner(), vec![expected_offset]);
            assert_eq!(bindings.get(&wide), Some(&json!(expected_offset)));
        }
    }
    Ok(())
}
