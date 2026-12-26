//! Compare the exact validator A guard and its conditional renderer bound.

use super::{resolve_providers, Result};
use crate::{
    bootstrap_calls, callable_source, hash, native_projection::PACKAGES,
    scalar_source::canonical_ast_tests::run, validation, Package, Server,
};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{checked_calls, dispatch::checked_dispatch, SIGNATURE},
        DirectCall, Expression as E, ScalarType, Statement as S, BOOTSTRAP_LENGTH_CONTRACT,
        BOOTSTRAP_SCALAR_FRAME_RENDERER,
    },
    named_function_text::NamedFunctionText,
    FunctionSignature,
};
use quote::ToTokens;
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Block,
};

const SCHEMA: &str = "llmlang-frame-validator-wide-allocation/v1";
const RENDERER_BODY: &str = "719388ae866ca3ad6b6f1762fa4d3eb865b6c4d0b87b4a3bbeac0b1bc9d77953";
const PREMISES: [&str; 3] = [
    "preceding frame, stride and reader paths supply the observations of this record",
    "block end is partitioned by zero and the padding fact comes from the two trailing record bytes",
    "the archived renderer visits the same record and its A expression uses the same operand bytes",
];

#[derive(Clone, Serialize)]
struct Bindings {
    selected: u32,
    chosen: u32,
    opcode: u32,
    wide: u32,
    block_end: u32,
    trailing: u32,
    first: u32,
    second: u32,
}

#[derive(Clone, Serialize)]
struct Query {
    source_hash: String,
    named_source_hash: String,
    body_hash: String,
    language_profile: (String, String),
    signature: &'static str,
    provided_contract: &'static str,
    target: (&'static str, &'static str),
    ordered_calls: [DirectCall; 5],
    providers: Vec<Value>,
    arm_path: String,
    arm: S,
    profile: S,
    bindings: Bindings,
    renderer: Value,
    premises: [&'static str; 3],
}

fn let_id(statement: &S) -> Result<u32> {
    match statement {
        S::Let { id, .. } => Ok(*id),
        _ => Err(validation("missing wide allocation observation binding")),
    }
}

// Check the archived caller-side expression against its own complete typed
// identity. This does not run the renderer or reuse its conditional Z3 result.
fn renderer_scope() -> Result<Value> {
    let fail = || validation("changed archived renderer A operand or high digit");
    let owner = Server::load_snapshot(&Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0;
    let package = owner.package();
    let row = &package.tables["functions"][BOOTSTRAP_SCALAR_FRAME_RENDERER];
    let source = row["canonical_body"].as_str().ok_or_else(fail)?;
    let imports = bootstrap_calls::byte_vectors(&package)?;
    let body = callable_source::project_with_imports(
        &package,
        package.function_signature(row).map_err(validation)?,
        source,
        &imports,
    )?;
    if body.body_hash().map_err(validation)? != RENDERER_BODY {
        return Err(fail());
    }

    struct Allocations(Vec<Block>);
    impl VisitMut for Allocations {
        fn visit_arm_mut(&mut self, arm: &mut syn::Arm) {
            let pattern: syn::Pat = parse_quote!(b'a' | b'A');
            if arm.pat.to_token_stream().to_string() == pattern.to_token_stream().to_string()
                && arm.guard.is_none()
            {
                if let syn::Expr::Block(block) = arm.body.as_ref() {
                    self.0.push(block.block.clone());
                }
            }
            visit_mut::visit_arm_mut(self, arm);
        }
    }

    let mut syntax: Block = syn::parse_str(source).map_err(validation)?;
    let table: syn::Stmt = parse_quote!(let hex = b"0123456789abcdef";);
    let records = syntax
        .stmts
        .iter()
        .find_map(|statement| match statement {
            syn::Stmt::Expr(syn::Expr::While(records), None) => Some(&records.body.stmts),
            _ => None,
        })
        .ok_or_else(fail)?;
    let operands: Block = parse_quote!({
        let opcode = input[offset];
        let first = input[offset + 1];
        let second = input[offset + 2];
    });
    let same = |actual: &syn::Stmt, expected: &syn::Stmt| {
        actual.to_token_stream().to_string() == expected.to_token_stream().to_string()
    };
    if !same(syntax.stmts.first().ok_or_else(fail)?, &table)
        || records.len() < operands.stmts.len()
        || !records
            .iter()
            .zip(&operands.stmts)
            .all(|(actual, expected)| same(actual, expected))
    {
        return Err(fail());
    }
    let mut allocations = Allocations(Vec::new());
    allocations.visit_block_mut(&mut syntax);
    let [allocation] = allocations.0.as_slice() else {
        return Err(fail());
    };
    let expected: Block = parse_quote!({
        let length = if opcode == b'A' {
            (first as Usize) * 256 + (second as Usize)
        } else {
            (first as Usize) + 1
        };
        let digits = [hex[length / 256], hex[(length / 16) % 16], hex[length % 16]];
    });
    if allocation.stmts.len() < expected.stmts.len()
        || !allocation
            .stmts
            .iter()
            .zip(&expected.stmts)
            .all(|(actual, expected)| same(actual, expected))
    {
        return Err(fail());
    }
    Ok(json!({
        "archive_implementation": BOOTSTRAP_SCALAR_FRAME_RENDERER,
        "body_hash": RENDERER_BODY,
        "source_hash": hash(&("llmlang-renderer-source/v1", source))?,
        "signature_hash": row["function_signature_hash"],
        "provided_contract": row["provided_contract_hash"],
        "table_extent": 16,
        "operand_offsets": [1, 2],
        "high_digit_divisor": 256,
    }))
}

fn derive(source: &str, signature: &FunctionSignature, package: &Package) -> Result<Query> {
    let fail = || validation("changed exact validator A source or projection");
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != SIGNATURE {
        return Err(fail());
    }
    let syntax: Block = syn::parse_str(source).map_err(validation)?;
    let body = callable_source::project_named_byte_body(package, signature.clone(), &syntax)?;
    let ordered_calls = checked_calls(&body).map_err(validation)?;
    let named = NamedFunctionText::render_frame_validator_candidate(&syntax).map_err(validation)?;
    let replay = callable_source::project_named_byte_body(
        package,
        signature.clone(),
        &syn::parse_str(&named).map_err(validation)?,
    )?;
    if replay != body {
        return Err(fail());
    }
    let providers = resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, &ordered_calls)?
        .iter().map(|edge| {
            let row = &package.tables["functions"][&edge.callee_impl_hash];
            json!({"implementation":edge.callee_impl_hash, "body":row["body_hash"],
                "signature":row["function_signature_hash"], "required_contract":edge.required_contract_hash})
        }).collect();
    let dispatch = checked_dispatch(&body).map_err(validation)?;
    let arm_path = dispatch
        .arms
        .into_iter()
        .find(|arm| arm.opcodes == "A")
        .ok_or_else(fail)?
        .path;
    let wire = json!({"body":body});
    let arm = serde_json::from_value(wire.pointer(&arm_path).ok_or_else(fail)?.clone())?;
    let (outer, records) = body
        .statements
        .iter()
        .enumerate()
        .find_map(|(index, statement)| match statement {
            S::While { body, .. } => Some((index, body.as_slice())),
            _ => None,
        })
        .ok_or_else(fail)?;
    let [.., _, _, _, block_end, _, _, _] = &body.statements[..outer] else {
        return Err(fail());
    };
    let [_, _, _, _, opcode, first, second, _, _, trailing, ..] = records else {
        return Err(fail());
    };
    let [.., chosen, S::Block { statements: arms }, _, _, _, _] = records else {
        return Err(fail());
    };
    let profile = body.statements.get(4).ok_or_else(fail)?.clone();
    let selected = arms.first().ok_or_else(fail)?;
    Ok(Query {
        source_hash: hash(&("llmlang-validator-source/v1", source))?,
        named_source_hash: hash(&("llmlang-validator-named/v1", named))?,
        body_hash: body.body_hash().map_err(validation)?,
        language_profile: (
            package.manifest.language_version.clone(),
            package.manifest.language_component_registry_digest.clone(),
        ),
        signature: SIGNATURE,
        provided_contract: BOOTSTRAP_LENGTH_CONTRACT,
        target: ("", ""),
        ordered_calls,
        providers,
        arm_path,
        arm,
        bindings: Bindings {
            selected: let_id(selected)?,
            chosen: let_id(chosen)?,
            opcode: let_id(opcode)?,
            wide: let_id(&profile)?,
            block_end: let_id(block_end)?,
            trailing: let_id(trailing)?,
            first: let_id(first)?,
            second: let_id(second)?,
        },
        profile,
        renderer: renderer_scope()?,
        premises: PREMISES,
    })
}

fn replay(query: &Query) -> Result<(u16, u16, u16)> {
    let bad_arm = || validation("unsupported validator A branch shape");
    let id = &query.bindings;
    let S::If {
        condition,
        then_branch,
        else_branch,
    } = &query.arm
    else {
        return Err(bad_arm());
    };
    let [capacity, _, _, _] = then_branch.as_slice() else {
        return Err(bad_arm());
    };
    if !else_branch.is_empty() {
        return Err(bad_arm());
    }
    let capacity = let_id(capacity)?;
    let gate = [S::Return {
        value: condition.clone(),
    }];

    for profile in 0..=u8::MAX {
        let (_, actual) = run(
            std::slice::from_ref(&query.profile),
            BTreeMap::from([(0, json!([b'L', b'S', profile]))]),
        );
        if actual.get(&id.wide) != Some(&json!(profile == b'W')) {
            return Err(validation(format!(
                "validator A profile differs for {profile}"
            )));
        }
    }
    // The typed guard identified by checked_dispatch partitions block end
    // exactly by zero. Both profile Boolean states are covered separately
    // from all profile bytes, without assuming any other header accepts.
    for opcode in 0..=u8::MAX {
        for flags in 0..16 {
            let selected = flags & 1 != 0;
            let wide = flags & 2 != 0;
            let block_end = flags & 4 != 0;
            let trailing = flags & 8 != 0;
            let (actual, _) = run(
                &gate,
                BTreeMap::from([
                    (id.selected, json!(selected)),
                    (id.opcode, json!(opcode)),
                    (id.wide, json!(wide)),
                    (id.block_end, json!(u8::from(block_end))),
                    (id.trailing, json!(trailing)),
                ]),
            );
            let expected = opcode == b'A' && wide && !selected && !block_end && trailing;
            if actual != Some(json!(expected)) {
                return Err(validation(format!(
                    "validator A gate differs for opcode {opcode}, flags {flags}"
                )));
            }
        }
    }

    let mut accepted = 0;
    let mut largest_capacity = 0;
    let mut largest_digit = 0;
    for high in 0..=u8::MAX {
        for low in 0..=u8::MAX {
            let oracle = u16::from_be_bytes([high, low]);
            let allowed = (1..=1285).contains(&oracle);
            let (returned, observations) = run(
                then_branch,
                BTreeMap::from([
                    (id.first, json!(high)),
                    (id.second, json!(low)),
                    (id.chosen, json!(0)),
                    (id.selected, json!(false)),
                ]),
            );
            let expected = if allowed {
                (None, b'a', true)
            } else {
                (Some(json!(false)), 0, false)
            };
            if observations.get(&capacity) != Some(&json!(oracle))
                || returned != expected.0
                || observations.get(&id.chosen) != Some(&json!(expected.1))
                || observations.get(&id.selected) != Some(&json!(expected.2))
            {
                return Err(validation(format!(
                    "validator A capacity or effects differ for bytes [{high}, {low}]"
                )));
            }
            if allowed {
                accepted += 1;
                let digit = oracle / 256;
                if digit != u16::from(high) || digit >= 16 {
                    return Err(validation(
                        "selected validator A capacity does not fit the renderer hex table",
                    ));
                }
                largest_capacity = largest_capacity.max(oracle);
                largest_digit = largest_digit.max(digit);
            }
        }
    }
    Ok((accepted, largest_capacity, largest_digit))
}

/// Exercise the exact A observation partition, numeric result and binding negatives.
pub(crate) fn check_controls(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
) -> Result<()> {
    let query = derive(source, signature, package)?;
    let identity = hash(&(SCHEMA, &query))?;
    let (accepted, largest_capacity, largest_digit) = replay(&query)?;
    assert_eq!((accepted, largest_capacity, largest_digit), (1285, 1285, 5));

    for (before, after) in [
        ("capacity > 1285", "capacity >= 1285"),
        ("first * 256 + second", "second * 256 + first"),
        (
            "b'A' if wide && block_end == 0 && trailing_zero",
            "b'A' if storage && block_end == 0 && trailing_zero",
        ),
    ] {
        let changed = source.replacen(before, after, 1);
        assert_ne!(
            source, changed,
            "missing wide allocation source control {before}"
        );
        assert!(derive(&changed, signature, package).is_err(), "{after}");
    }
    let mut changed = query.clone();
    let S::If { then_branch, .. } = &mut changed.arm else {
        unreachable!()
    };
    let S::Let {
        initializer: E::CheckedArithmetic { right, .. },
        ..
    } = &mut then_branch[0]
    else {
        unreachable!()
    };
    **right = E::Integer {
        ty: ScalarType::Usize,
        value: "0".into(),
    };
    assert_ne!(identity, hash(&(SCHEMA, &changed))?);
    assert!(replay(&changed).is_err());

    let mut changed = query.clone();
    let S::If { condition, .. } = &mut changed.arm else {
        unreachable!()
    };
    *condition = E::Bool { value: true };
    assert!(replay(&changed).is_err());

    let mut stale = query;
    stale.providers[0]["body"] = json!("ff".repeat(32));
    assert_ne!(identity, hash(&(SCHEMA, &stale))?);
    println!("Exact validator wide-allocation replay {identity}: 256 profile bytes, 4096 guard rows, 65536 operand pairs; accepted {accepted}, largest digit {largest_digit}");
    Ok(())
}
