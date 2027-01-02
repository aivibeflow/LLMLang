//! Verify the operations consumed by numeric expressions independently of
//! the package or exported name selected at each call site.
use crate::{
    changes, generic_arithmetic, native, scalar_replay,
    unified_source::{self, SequenceOperation, SequenceProfile},
    validation, Result,
};
use llmlang_spg::{
    canonical_ast::{
        BodyType, CheckedArithmetic, Comparison, Expression, ScalarCallableForm,
        ScalarCallableKind, ScalarType, Statement,
    },
    semantic_identity::SemanticFunction,
    Package,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

fn invalid() -> crate::ServerError {
    validation("numeric provider does not establish the required operation")
}

fn contract(package: &Package, actual: &str, rules: &[Value]) -> Result<()> {
    changes::check_exact_function_contract(package, actual)?;
    let hashes = rules
        .iter()
        .map(changes::rule_identity)
        .collect::<Result<BTreeSet<_>>>()?;
    let expected =
        changes::contract_identity(&package.manifest, "function", &Value::Null, hashes.iter())?;
    if expected != actual {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn check(package: &Package, row: &Value, role: &str) -> Result<()> {
    if !unified_source::is_unified_row(package, row)
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
    {
        return Err(invalid());
    }
    if let Some(profile) = SequenceProfile::decode(&row["canonical_body"]) {
        let required = match role {
            "slice_position" => SequenceOperation::SlicePosition,
            "filter" => SequenceOperation::Filter,
            "split" => SequenceOperation::Split,
            "advance" => SequenceOperation::Advance,
            "zip" => SequenceOperation::Zip,
            "exclusive_cursor" => SequenceOperation::ExclusiveCursor,
            "and_then" => SequenceOperation::AndThen,
            _ => return Err(invalid()),
        };
        if profile.operation != required {
            return Err(invalid());
        }
        unified_source::sequence_source(package, row, profile)?;
        return Ok(());
    }
    let provided = row["provided_contract_hash"].as_str().ok_or_else(invalid)?;
    let signature = package.function_signature(row).map_err(validation)?.typed;
    let prototype = llmlang_spg::function_signature_text(&signature).map_err(validation)?;
    let ast = unified_source::decode_row(package, row)?;
    let body = &ast.body;
    if body.callable_kind != ScalarCallableKind::Synchronous {
        return Err(invalid());
    }
    let name = signature["parameters"][0]["name"]
        .as_str()
        .ok_or_else(invalid)?;
    match role {
        "empty" => {
            contract(package, provided, &[])?;
            // Existing direct observations must still pass their stored
            // named replay and the separate intrinsic shadowing check.
            let key = row["impl_hash"].as_str().ok_or_else(invalid)?;
            SemanticFunction::from_row(key, row).map_err(validation)?;
            if !unified_source::is_empty_sequence(row) {
                return Err(invalid());
            }
            unified_source::reference_ir(package, row)?;
            prove_empty(body, None)?;
        }
        "checked_add" | "checked_sub" | "checked_mul" => {
            if native::generic_arithmetic(package, row, &signature).is_none() {
                return Err(invalid());
            }
            let op = match role {
                "checked_add" => "+",
                "checked_sub" => "-",
                _ => "*",
            };
            let other = signature["parameters"][1]["name"]
                .as_str()
                .ok_or_else(invalid)?;
            let expression = format!("{name} {op} {other}");
            contract(
                package,
                provided,
                &[
                    json!({"kind":"ensures","predicate":format!("result == {expression}")}),
                    json!({"kind":"error_declaration","error_label":"ArithmeticOverflow"}),
                    json!({"kind":"error_guard","error_label":"ArithmeticOverflow",
                    "predicate":format!("{expression} < integer_min or {expression} > integer_max")}),
                ],
            )?;
            // The shared checker verifies both operand slots and the option result.
            let ir = generic_arithmetic::checked_ir(package, row)?;
            if ir[0][1][1] != op {
                return Err(invalid());
            }
        }
        "digit" => {
            if prototype != format!("({name}: U8) -> Bool")
                || body.parameters != [BodyType::Scalar(ScalarType::U8)]
                || body.result != BodyType::Scalar(ScalarType::Bool)
                || body.callable_form != ScalarCallableForm::Ordinary
            {
                return Err(invalid());
            }
            contract(package, provided, &[])?;
            let ir = unified_source::scalar_ir(package, row)?;
            check_byte_predicate(name, &ir, |byte| byte.is_ascii_digit())?;
        }
        "magnitude" => {
            if prototype != format!("({name}: I64) -> U64")
                || body.parameters != [BodyType::Scalar(ScalarType::I64)]
                || body.result != BodyType::Scalar(ScalarType::U64)
                || body.callable_form != ScalarCallableForm::Total
            {
                return Err(invalid());
            }
            contract(
                package,
                provided,
                &[json!({"kind":"ensures","predicate":format!(
                    "({name} < 0 and result == -{name}) or ({name} >= 0 and result == {name})"
                )})],
            )?;
            for domain in [[i64::MIN as i128, -1], [0, i64::MAX as i128]] {
                let result = affine_block(
                    &body.statements,
                    BTreeMap::from([(0, (ScalarType::I64, domain))]),
                );
                if result != Some(Some((ScalarType::U64, domain.map(i128::abs)))) {
                    return Err(invalid());
                }
            }
        }
        _ => return Err(invalid()),
    }
    Ok(())
}

/// Prove one checked operation on the original inputs. Copies neither
/// change operands nor introduce faults. No additional evaluations may
/// be discarded, even if their results are dead.
pub(super) fn checked_binary(
    body: &llmlang_spg::canonical_ast::ScalarBody,
    expected: CheckedArithmetic,
    ty: ScalarType,
) -> bool {
    #[derive(Clone, Copy, PartialEq)]
    enum Value {
        Input(u32),
        Computed,
    }
    let integer = BodyType::Scalar(ty);
    if ty.integer_bounds().is_none()
        || body.callable_kind != ScalarCallableKind::Synchronous
        || body.callable_form != ScalarCallableForm::Ordinary
        || body.parameters != [integer.clone(), integer.clone()]
        || body.result != integer
    {
        return false;
    }
    let Some((Statement::Return { value }, prefix)) = body.statements.split_last() else {
        return false;
    };
    let mut env = BTreeMap::from([(0, Value::Input(0)), (1, Value::Input(1))]);
    // A typed local can introduce a proof-mode conversion even when the
    // source and destination agree. Its VCG obligation is still generated.
    fn operand(mut expr: &Expression, ty: ScalarType) -> &Expression {
        while let Expression::IntegerConversion {
            source,
            target,
            mode: llmlang_spg::canonical_ast::ConversionMode::Proof,
            operand,
        } = expr
        {
            if *source != ty || *target != ty {
                break;
            }
            expr = operand;
        }
        expr
    }

    let mut evaluated = false;
    let mut evaluate = |expr: &Expression, env: &BTreeMap<u32, Value>| {
        let lookup = |input: &Expression| match operand(input, ty) {
            Expression::Binding { id } => env.get(id).copied(),
            _ => None,
        };
        let Expression::CheckedArithmetic { operator, left, right } = operand(expr, ty) else {
            return lookup(expr);
        };
        if evaluated || *operator != expected {
            return None;
        }
        evaluated = true;
        match (lookup(left)?, lookup(right)?) {
            (Value::Input(0), Value::Input(1)) => Some(Value::Computed),
            (Value::Input(1), Value::Input(0))
                if matches!(operator, CheckedArithmetic::Add | CheckedArithmetic::Multiply) =>
            {
                Some(Value::Computed)
            }
            _ => None,
        }
    };
    for statement in prefix {
        let Statement::Let { id, ty, initializer } = statement else {
            return false;
        };
        let Some(value) = evaluate(initializer, &env) else {
            return false;
        };
        if *ty != integer || env.insert(*id, value).is_some() {
            return false;
        }
    }
    evaluate(value, &env) == Some(Value::Computed)
}

pub(super) fn shared_predicate(
    package: &Package,
    row: &Value,
    role: &str,
    providers: &BTreeMap<String, &crate::Program>,
    target: native::Target<'_>,
) -> Result<Value> {
    if role != "empty" {
        return Err(invalid());
    }
    let instance = crate::shared_call::instance(package, row)?;
    let premise = instance.premise(providers, target)?;
    let body = unified_source::decode_row(package, row)?.body;
    prove_empty(&body, Some(&premise))?;
    Ok(premise)
}

/// A sequence is empty precisely on the singleton zero. The two
/// intervals cover every source length, including zero-sized elements.
fn prove_empty(
    body: &llmlang_spg::canonical_ast::ScalarBody,
    premise: Option<&Value>,
) -> Result<()> {
    use llmlang_spg::canonical_ast::BorrowRole;
    if body.callable_kind != ScalarCallableKind::Synchronous
        || body.callable_form != ScalarCallableForm::Ordinary
        || body.result != BodyType::Scalar(ScalarType::Bool)
        || !matches!(
            body.parameters.as_slice(),
            [BodyType::Sequence {
                role: BorrowRole::Shared,
                ..
            }]
        )
    {
        return Err(invalid());
    }
    let [Statement::Return {
        value:
            Expression::Compare {
                operator,
                left,
                right,
            },
    }] = body.statements.as_slice()
    else {
        return Err(invalid());
    };
    match (&**left, premise) {
        (Expression::SliceLen { operand }, None) if **operand == Expression::Binding { id: 0 } => {}
        (Expression::PackageCall { arguments, .. }, Some(fact))
            if matches!(arguments.as_slice(), [Expression::Binding { id: 0 }])
                && fact["outcomes"] == json!([{"kind":"source_operation","operation":"len"}]) => {}
        _ => return Err(invalid()),
    }
    let Expression::Integer {
        ty: ScalarType::Usize,
        value,
    } = &**right
    else {
        return Err(invalid());
    };
    let bound = [i128::from(value.parse::<u64>().map_err(validation)?); 2];
    for (interval, expected) in [([0, 0], true), ([1, i128::from(u64::MAX)], false)] {
        if uniform(*operator, interval, bound) != Some(expected) {
            return Err(invalid());
        }
    }
    Ok(())
}

/// Two affine operands are ordered throughout an interval if their
/// endpoint comparisons agree. Equality additionally needs an identical
/// pair or a strict order throughout: crossing lines may meet inside.
fn uniform(op: Comparison, a: [i128; 2], b: [i128; 2]) -> Option<bool> {
    let compare = match op {
        Comparison::Less => i128::lt,
        Comparison::LessOrEqual => i128::le,
        Comparison::Greater => i128::gt,
        Comparison::GreaterOrEqual => i128::ge,
        Comparison::Equal | Comparison::NotEqual => {
            if a[0].cmp(&b[0]) != a[1].cmp(&b[1]) {
                return None;
            }
            return Some((a == b) == (op == Comparison::Equal));
        }
    };
    let value = compare(&a[0], &b[0]);
    (value == compare(&a[1], &b[1])).then_some(value)
}

/// A rule-free predicate has no postcondition to reuse. Replay the entire
/// finite domain in the scalar interpreter without admitting any callees.
fn check_byte_predicate(name: &str, ir: &Value, expected: impl Fn(u8) -> bool) -> Result<()> {
    let program = json!({"schema":"llmlang-spg/v1","functions":{"predicate":{
        "params":[[name,"u8"]],"result":"bool","body":ir
    }}});
    for input in u8::MIN..=u8::MAX {
        let args = serde_json::Map::from_iter([(name.to_owned(), json!(input))]);
        let result = scalar_replay::evaluate(&program, "predicate", &args, |_, _, _| {
            Err(scalar_replay::ReplayError::Diagnostic(
                "unexpected predicate call".into(),
            ))
        })
        .map_err(|_| invalid())?;
        if !result["error"].is_null() || result["value"] != expected(input) {
            return Err(invalid());
        }
    }
    Ok(())
}

// An affine expression on an interval is determined by its endpoint
// values. Check every intermediate range, including before a conversion.
// Only take a branch if its linear comparison holds uniformly.
type Affine = (ScalarType, [i128; 2]);
type Environment = BTreeMap<u32, Affine>;

fn affine(expr: &Expression, env: &Environment) -> Option<Affine> {
    let (kind, values) = match expr {
        Expression::Binding { id } => *env.get(id)?,
        Expression::I64 { value } => (ScalarType::I64, [i128::from(*value); 2]),
        Expression::Integer { ty, value } => (*ty, [value.parse().ok()?; 2]),
        Expression::IntegerConversion {
            target, operand, ..
        } => (*target, affine(operand, env)?.1),
        Expression::CheckedArithmetic {
            operator,
            left,
            right,
        } => {
            let (ty, a) = affine(left, env)?;
            let (other, b) = affine(right, env)?;
            if ty != other {
                return None;
            }
            let endpoints = match operator {
                CheckedArithmetic::Add => [a[0] + b[0], a[1] + b[1]],
                CheckedArithmetic::Subtract => [a[0] - b[0], a[1] - b[1]],
                _ => return None,
            };
            (ty, endpoints)
        }
        _ => return None,
    };
    let (min, max) = kind.integer_bounds()?;
    values
        .iter()
        .all(|v| (min..=max).contains(v))
        .then_some((kind, values))
}

fn affine_block(stmts: &[Statement], mut env: Environment) -> Option<Option<Affine>> {
    for stmt in stmts {
        match stmt {
            Statement::Let {
                id, initializer, ..
            } => {
                let value = affine(initializer, &env)?;
                if env.insert(*id, value).is_some() {
                    return None;
                }
            }
            Statement::Return { value } => return Some(Some(affine(value, &env)?)),
            Statement::If {
                condition:
                    Expression::Compare {
                        operator,
                        left,
                        right,
                    },
                then_branch,
                else_branch,
            } => {
                let (ty, a) = affine(left, &env)?;
                let (other, b) = affine(right, &env)?;
                if ty != other {
                    return None;
                }
                let selected = uniform(*operator, a, b)?;
                let branch = if selected { then_branch } else { else_branch };
                if let Some(outcome) = affine_block(branch, env.clone())? {
                    return Some(Some(outcome));
                }
            }
            _ => return None,
        }
    }
    Some(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_binary_tracks_values_and_preserves_faults() {
        use CheckedArithmetic::*;
        use Expression::{Binding, CheckedArithmetic as Binary};
        let ty = ScalarType::I32;
        let integer = BodyType::Scalar(ty);
        let copy = |id, initializer| Statement::Let {
            id,
            ty: integer.clone(),
            initializer,
        };
        let binary = |operator, a, b| Binary {
            operator,
            left: Box::new(Binding { id: a }),
            right: Box::new(Binding { id: b }),
        };
        for op in [Add, Subtract, Multiply, Divide, Remainder] {
            let mut body = llmlang_spg::canonical_ast::ScalarBody {
                callable_form: Default::default(),
                callable_kind: Default::default(),
                parameters: vec![integer.clone(); 2],
                result: integer.clone(),
                statements: vec![
                    copy(2, Binding { id: 1 }),
                    copy(3, binary(op, 0, 2)),
                    Statement::Return { value: Binding { id: 3 } },
                ],
            };
            assert!(checked_binary(&body, op, ty));
            assert!(!checked_binary(&body, op, ScalarType::I64));
            let convert = |source, target| Expression::IntegerConversion {
                source,
                target,
                mode: llmlang_spg::canonical_ast::ConversionMode::Proof,
                operand: Box::new(Binding { id: 1 }),
            };
            body.statements[0] = copy(2, convert(ty, ScalarType::I8));
            assert!(!checked_binary(&body, op, ty));
            body.statements[0] = copy(2, convert(ty, ty));
            assert!(checked_binary(&body, op, ty));
            body.statements[1] = copy(3, binary(op, 2, 0));
            assert_eq!(checked_binary(&body, op, ty), matches!(op, Add | Multiply));
            body.statements[1] = copy(3, binary(op, 1, 2));
            assert!(!checked_binary(&body, op, ty));
            body.statements[1] = copy(3, binary(op, 0, 2));
            body.statements.insert(2, copy(4, binary(op, 0, 1)));
            assert!(!checked_binary(&body, op, ty));
        }
    }

    #[test]
    fn numeric_operations_follow_provider_semantics_without_exports() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib");
        let mut package = llmlang_spg::load(
            &path,
            llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
            Default::default(),
        )
        .unwrap();
        let cases = [
            ("position", "slice_position"),
            ("filter", "filter"),
            ("split", "split"),
            ("is_empty", "empty"),
            ("next", "advance"),
            ("zip", "zip"),
            ("iter_mut", "exclusive_cursor"),
            ("is_ascii_digit", "digit"),
            ("and_then", "and_then"),
            ("checked_mul", "checked_mul"),
            ("checked_sub", "checked_sub"),
            ("checked_add", "checked_add"),
            ("unsigned_abs", "magnitude"),
        ];
        let rows = cases.map(|(name, role)| {
            let interface = format!("stdlib.{name}");
            let binding = package.tables["bindings"]
                .values()
                .find(|binding| {
                    package.tables["interfaces"][binding["interface_hash"].as_str().unwrap()]
                        ["name"]
                        == interface
                })
                .unwrap();
            (
                role,
                package.tables["functions"][binding["impl_hash"].as_str().unwrap()].clone(),
            )
        });
        package.tables.get_mut("interfaces").unwrap().clear();
        package.tables.get_mut("bindings").unwrap().clear();
        for (i, (role, row)) in rows.iter().enumerate() {
            check(&package, row, role).unwrap_or_else(|error| panic!("{role}: {error:?}"));
            let other = rows[(i + 1) % rows.len()].0;
            assert!(
                check(&package, row, other).is_err(),
                "{role} accepted as {other}"
            );
        }
    }

    #[test]
    fn selected_observation_requires_a_uniform_result_and_the_exact_provider() -> Result<()> {
        use llmlang_spg::named_function_text::shared_call;
        let (provider, mut package, reference, declaration) =
            crate::shared_call::observation_fixture()?;
        let providers = BTreeMap::from([(provider.name.clone(), &provider)]);
        let target = native::LINUX_X86_64;
        let sig = llmlang_spg::parse_function_signature(
            &package.manifest,
            "<Element>(items: Sequence<Element>) -> Bool",
        )
        .map_err(validation)?;
        let signature = package
            .stage_function_signature(&sig.typed)
            .map_err(validation)?;
        for (predicate, expected) in [
            ("== 0", true),
            ("< 1", true),
            ("<= 0", true),
            ("<= 1", false),
            ("!= 19", false),
            ("> 0", false),
            (">= 0", false),
            ("== 17", false),
        ] {
            let source = format!("{{ builtin::len(items) {predicate} }}");
            let (named, ast) = shared_call::project(&sig, &source, reference.clone(), &declaration)
                .map_err(validation)?;
            let function = SemanticFunction::from_projection(
                &signature,
                ast,
                &reference.required_contract_hash,
                "",
                "",
                Some(named),
            )
            .map_err(validation)?;
            let row = function.to_row().map_err(validation)?;
            package
                .tables
                .get_mut("functions")
                .unwrap()
                .insert(function.impl_hash.clone(), row.clone());
            let check =
                |providers, target| shared_predicate(&package, &row, "empty", providers, target);
            let actual = check(&providers, target);
            assert_eq!(actual.is_ok(), expected, "{source}: {actual:?}");
            if expected {
                let fact = actual?;
                assert_eq!(fact["caller_impl_hash"], function.impl_hash);
                assert_eq!(fact["implementation_proof"]["status"], "ASSUMED");
                assert_eq!(
                    fact["assumptions"],
                    json!([fact["implementation_proof"]["primitive_contract_hash"]])
                );
                assert!(check(&providers, native::MACOS_AARCH64).is_err());
                let missing = BTreeMap::new();
                assert!(check(&missing, target).is_err());
                let mut stale = provider.clone();
                stale
                    .tables
                    .get_mut("bindings")
                    .unwrap()
                    .retain(|_, row| row["impl_hash"] != fact["impl_hash"]);
                assert!(check(&BTreeMap::from([(provider.name.clone(), &stale)]), target).is_err());
            }
        }
        Ok(())
    }

    #[test]
    fn finite_predicate_check_rejects_a_single_wrong_result() {
        let ir = json!([["return", ["bin", "<", ["var", "input"], ["u8", 255]]]]);
        check_byte_predicate("input", &ir, |input| input < 255).unwrap();
        assert!(check_byte_predicate("input", &ir, |_| true).is_err());
    }

    #[test]
    fn affine_proof_refuses_nonuniform_guards_and_intermediate_overflow() {
        assert_eq!(
            affine(&Expression::I64 { value: i64::MIN }, &Environment::new()),
            Some((ScalarType::I64, [i128::from(i64::MIN); 2]))
        );
        let env = BTreeMap::from([(0, (ScalarType::I8, [-128, 127]))]);
        let x = Box::new(Expression::Binding { id: 0 });
        let zero = Box::new(Expression::Integer {
            ty: ScalarType::I8,
            value: "0".into(),
        });
        let negated = Expression::CheckedArithmetic {
            operator: CheckedArithmetic::Subtract,
            left: zero.clone(),
            right: x.clone(),
        };
        assert_eq!(affine(&negated, &env), None);
        let branch = Statement::If {
            condition: Expression::Compare {
                operator: Comparison::Less,
                left: x,
                right: zero,
            },
            then_branch: vec![Statement::Return { value: negated }],
            else_branch: vec![],
        };
        assert_eq!(affine_block(&[branch], env), None);
    }
}
