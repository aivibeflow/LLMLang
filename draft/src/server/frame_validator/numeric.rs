//! Conditional integer interval checks for the Stage 2 validator's typed numeric sites.

use super::super::{validation, Result};
use llmlang_spg::canonical_ast::{
    frame_validator::numeric::{Operand, Operation, Site},
    ScalarType,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use ScalarType::{Usize, I32, U8};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
struct Interval {
    minimum: i128,
    maximum: i128,
}

impl Interval {
    const fn new(minimum: i128, maximum: i128) -> Self {
        Self { minimum, maximum }
    }

    fn contains(self, value: Self) -> bool {
        self.minimum <= value.minimum
            && value.minimum <= value.maximum
            && value.maximum <= self.maximum
    }
}

const GUARDED_LENGTH: Interval = Interval::new(0, i32::MAX as i128);
const FRAME_LENGTH: Interval = Interval::new(9, 1284);
const COUNT: Interval = Interval::new(1, 256);
const RECORD: Interval = Interval::new(0, 255);
const OFFSET: Interval = Interval::new(4, 1279);
const BYTE: Interval = Interval::new(0, u8::MAX as i128);
const CLEAR_CURSOR: Interval = Interval::new(0, 254);

fn representation(ty: ScalarType) -> Result<(&'static str, Interval)> {
    match ty {
        Usize => Ok(("USize", Interval::new(0, u64::MAX as i128))),
        I32 => Ok(("I32", Interval::new(i32::MIN as i128, i32::MAX as i128))),
        U8 => Ok(("U8", BYTE)),
        _ => Err(validation("unsupported validator numeric representation")),
    }
}

/// Resolve a named premise or retrieve the checked interval of an earlier site.
fn operand(
    operand: &Operand,
    expected: ScalarType,
    previous: &BTreeMap<&str, (ScalarType, Interval)>,
) -> Result<Interval> {
    match operand {
        Operand::Literal(value) => Ok(Interval::new((*value).into(), (*value).into())),
        Operand::GuardedLength if expected == Usize => Ok(GUARDED_LENGTH),
        Operand::FrameLength if expected == Usize => Ok(FRAME_LENGTH),
        Operand::Count if expected == Usize => Ok(COUNT),
        Operand::Record if expected == Usize => Ok(RECORD),
        Operand::Offset if expected == Usize => Ok(OFFSET),
        Operand::SignedStride if expected == I32 => Ok(OFFSET),
        Operand::SignedOpcode if expected == I32 => Ok(BYTE),
        Operand::ReaderByte if expected == U8 => Ok(BYTE),
        Operand::FrameByte if matches!(expected, U8 | Usize) => Ok(BYTE),
        Operand::ClearCursor if expected == Usize => Ok(CLEAR_CURSOR),
        Operand::NumericSite(path) => match previous.get(path.as_str()) {
            Some((ty, interval)) if *ty == expected => Ok(*interval),
            Some(_) => Err(validation(format!(
                "validator numeric dependency {path} changed type"
            ))),
            None => Err(validation(format!(
                "missing earlier validator numeric dependency {path}"
            ))),
        },
        _ => Err(validation(
            "unsupported validator numeric operand for the source type",
        )),
    }
}

/// Apply monotone endpoint arithmetic after checking that both operands are USize.
fn arithmetic(operation: &Operation, left: Interval, right: Interval) -> Result<Interval> {
    let (minimum, maximum) = match operation {
        Operation::Add => (
            left.minimum.checked_add(right.minimum),
            left.maximum.checked_add(right.maximum),
        ),
        Operation::Subtract => (
            left.minimum.checked_sub(right.maximum),
            left.maximum.checked_sub(right.minimum),
        ),
        Operation::Multiply => (
            left.minimum.checked_mul(right.minimum),
            left.maximum.checked_mul(right.maximum),
        ),
        Operation::Divide if right.minimum > 0 => (
            left.minimum.checked_div(right.maximum),
            left.maximum.checked_div(right.minimum),
        ),
        Operation::Divide => return Err(validation("validator numeric divisor can be zero")),
        _ => return Err(validation("unsupported validator checked arithmetic")),
    };
    let minimum = minimum
        .ok_or_else(|| validation("validator interval minimum exceeds widened arithmetic"))?;
    let maximum = maximum
        .ok_or_else(|| validation("validator interval maximum exceeds widened arithmetic"))?;
    Ok(Interval::new(minimum, maximum))
}

/// Check the operand vector, intermediate range, and target representation of a typed site.
fn checked_site(
    site: &Site,
    previous: &BTreeMap<&str, (ScalarType, Interval)>,
) -> Result<(ScalarType, Interval, Value)> {
    let (source, target, count) = match site.operation {
        Operation::Convert { source, target }
            if matches!(
                (source, target),
                (Usize, I32) | (I32, Usize) | (I32, U8) | (U8, Usize)
            ) =>
        {
            (source, target, 1)
        }
        Operation::Add | Operation::Subtract | Operation::Multiply | Operation::Divide => {
            (Usize, Usize, 2)
        }
        _ => return Err(validation("unsupported validator proof conversion")),
    };
    if site.operands.len() != count {
        return Err(validation("unexpected validator numeric operand count"));
    }
    let (source_type, source_range) = representation(source)?;
    let (target_type, target_range) = representation(target)?;
    let inputs = site
        .operands
        .iter()
        .map(|input| {
            let range = operand(input, source, previous)?;
            if !source_range.contains(range) {
                return Err(validation(
                    "validator numeric operand exceeds its source representation",
                ));
            }
            Ok(range)
        })
        .collect::<Result<Vec<_>>>()?;
    let result = match inputs.as_slice() {
        [value] => *value,
        [left, right] => arithmetic(&site.operation, *left, *right)?,
        _ => return Err(validation("unexpected validator numeric operand count")),
    };
    if !target_range.contains(result) {
        return Err(validation(
            "validator numeric result exceeds its target representation",
        ));
    }
    Ok((
        target,
        result,
        json!({
            "path": site.path,
            "operation": site.operation,
            "source_type": source_type,
            "target_type": target_type,
            "operands": inputs,
            "result": result
        }),
    ))
}

/// Check the ordered typed sites under the explicit source and provider premises.
pub(super) fn check(sites: &[Site]) -> Result<Value> {
    check_inventory(sites, 10)
}

/// Replay the ordinary body's shorter conversion sequence with the same intervals.
#[cfg(test)]
pub(super) fn check_ordinary(sites: &[Site]) -> Result<Value> {
    check_inventory(sites, 9)
}

fn check_inventory(sites: &[Site], expected_conversions: usize) -> Result<Value> {
    let mut previous = BTreeMap::new();
    let mut checks = Vec::with_capacity(sites.len());
    let mut proof_conversion_count = 0;
    for site in sites {
        if site.path.is_empty() || previous.contains_key(site.path.as_str()) {
            return Err(validation(
                "missing or repeated validator numeric site path",
            ));
        }
        let (ty, range, check) = checked_site(site, &previous).map_err(|error| {
            validation(format!("validator numeric site {}: {error}", site.path))
        })?;
        previous.insert(site.path.as_str(), (ty, range));
        checks.push(check);
        proof_conversion_count += usize::from(matches!(site.operation, Operation::Convert { .. }));
    }
    let arithmetic_count = checks.len() - proof_conversion_count;
    if (arithmetic_count, proof_conversion_count) != (17, expected_conversions) {
        return Err(validation(
            "incomplete validator numeric operation inventory",
        ));
    }
    Ok(json!({
        "status": "CHECKED_UNDER_EXPLICIT_PREMISES",
        "method": "checked_integer_interval_endpoints",
        "site_count": checks.len(),
        "arithmetic_count": arithmetic_count,
        "proof_conversion_count": proof_conversion_count,
        "premises": {
            "usize_width": 64,
            "guarded_length": GUARDED_LENGTH,
            "frame_length": FRAME_LENGTH,
            "count": COUNT,
            "record": RECORD,
            "offset": OFFSET,
            "signed_stride": OFFSET,
            "signed_opcode": BYTE,
            "frame_byte": BYTE,
            "reader_byte": BYTE,
            "clear_cursor": CLEAR_CURSOR
        },
        "checks": checks
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(path: &str, operation: Operation, operands: Vec<Operand>) -> Site {
        Site {
            path: path.into(),
            operation,
            operands,
        }
    }

    #[test]
    fn interval_checks_keep_full_wide_capacity_intermediates() -> Result<()> {
        let multiply = site(
            "product",
            Operation::Multiply,
            vec![Operand::FrameByte, Operand::Literal(256)],
        );
        let (ty, product, _) = checked_site(&multiply, &BTreeMap::new())?;
        let sum = site(
            "capacity",
            Operation::Add,
            vec![
                Operand::NumericSite(multiply.path.clone()),
                Operand::FrameByte,
            ],
        );
        let (_, capacity, _) = checked_site(
            &sum,
            &BTreeMap::from([(multiply.path.as_str(), (ty, product))]),
        )?;
        assert_eq!(product, Interval::new(0, 65280));
        assert_eq!(capacity, Interval::new(0, 65535));
        for a in 0..=255_u64 {
            for b in 0..=255_u64 {
                let value = i128::from((a << 8) | b);
                assert!(capacity.contains(Interval::new(value, value)));
            }
        }

        let narrowing = site(
            "checked_length",
            Operation::Convert {
                source: Usize,
                target: I32,
            },
            vec![Operand::GuardedLength],
        );
        let (_, narrowed, _) = checked_site(&narrowing, &BTreeMap::new())?;
        assert_eq!(narrowed, Interval::new(0, 2147483647));
        let opcode = site(
            "opcode",
            Operation::Convert {
                source: I32,
                target: U8,
            },
            vec![Operand::SignedOpcode],
        );
        let (_, widened_byte, _) = checked_site(&opcode, &BTreeMap::new())?;
        assert_eq!(widened_byte, Interval::new(0, 255));
        Ok(())
    }

    #[test]
    fn interval_checks_refuse_invalid_inputs_and_intermediates() {
        for bad in [
            site(
                "zero_divisor",
                Operation::Divide,
                vec![Operand::FrameLength, Operand::FrameByte],
            ),
            site(
                "future",
                Operation::Add,
                vec![Operand::NumericSite("later".into()), Operand::Literal(1)],
            ),
            site(
                "negative",
                Operation::Subtract,
                vec![Operand::Record, Operand::Literal(1)],
            ),
            site(
                "overflow",
                Operation::Add,
                vec![Operand::Literal(u64::MAX), Operand::Literal(1)],
            ),
            site(
                "widened_overflow",
                Operation::Multiply,
                vec![Operand::Literal(u64::MAX), Operand::Literal(u64::MAX)],
            ),
            site(
                "narrow",
                Operation::Convert {
                    source: I32,
                    target: U8,
                },
                vec![Operand::SignedStride],
            ),
            site(
                "wrong_vector",
                Operation::Multiply,
                vec![Operand::FrameByte],
            ),
        ] {
            assert!(
                checked_site(&bad, &BTreeMap::new()).is_err(),
                "{}",
                bad.path
            );
        }
        assert!(check(&[]).is_err());
    }
}
