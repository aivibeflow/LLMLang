//! Conditional integer bounds for the Stage 2 validator's typed memory accesses.

use super::super::{validation, Result};
use llmlang_spg::canonical_ast::frame_validator::memory::{Access, AccessKind, Extent, Index};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const MIN_INPUT: u64 = 9;
const MAX_INPUT: u64 = 1284;
const HEADER_LEN: u64 = 4;
const RECORD_WIDTH: u64 = 5;
const MAX_RECORDS: u64 = 256;
const ARRAY_LEN: u64 = 256;
const MAX_BYTE: u64 = u8::MAX as u64;

struct Bounds {
    class: &'static str,
    min_index: u64,
    max_index: u64,
    min_remaining: u64,
}

/// Check monotone index extrema or the correlated input margin for one derived site.
fn bounds(site: &Access) -> Result<Bounds> {
    let (class, min_index, max_index, min_remaining) = match (&site.kind, &site.extent, &site.index)
    {
        (AccessKind::Read, Extent::Input, Index::Header(offset)) if *offset < HEADER_LEN => {
            ("header", *offset, *offset, MIN_INPUT - *offset)
        }
        (AccessKind::Read, Extent::Input, Index::Operand(offset))
            if (1..RECORD_WIDTH).contains(offset) =>
        {
            // len - (header + width * record + offset) is smallest at
            // record = count - 1, after the exact layout and stride succeed.
            (
                "operand",
                HEADER_LEN + *offset,
                HEADER_LEN + RECORD_WIDTH * (MAX_RECORDS - 1) + *offset,
                RECORD_WIDTH - *offset,
            )
        }
        (kind, Extent::Array(length), index) if *length == ARRAY_LEN => {
            let (class, highest) = match (kind, index) {
                (AccessKind::Write, Index::Record) => ("record", MAX_RECORDS - 1),
                (AccessKind::Read, Index::OperandByte) => ("operand_byte", MAX_BYTE),
                (AccessKind::Write, Index::ClearCursor) => ("clear_cursor", MAX_RECORDS - 2),
                (AccessKind::Read, Index::LastRecord) => ("last_record", MAX_RECORDS - 1),
                _ => {
                    return Err(validation(format!(
                        "unsupported validator memory access at {}",
                        site.path
                    )))
                }
            };
            (class, 0, highest, length.saturating_sub(highest))
        }
        _ => {
            return Err(validation(format!(
                "unsupported validator memory access at {}",
                site.path
            )))
        }
    };
    if min_index > max_index || min_remaining == 0 {
        return Err(validation(format!(
            "validator index can reach its extent at {}",
            site.path
        )));
    }
    Ok(Bounds {
        class,
        min_index,
        max_index,
        min_remaining,
    })
}

/// Check the derived sites under explicit preflight premises without discharging those premises.
pub(super) fn check(accesses: &[Access]) -> Result<Value> {
    if accesses.is_empty() {
        return Err(validation("missing validator memory access sites"));
    }
    let mut paths = BTreeSet::new();
    let mut classes = BTreeMap::new();
    let mut sites = Vec::with_capacity(accesses.len());
    for access in accesses {
        if access.path.is_empty() || !paths.insert(access.path.as_str()) {
            return Err(validation(
                "missing or repeated validator memory access path",
            ));
        }
        let checked = bounds(access)?;
        *classes.entry(checked.class).or_insert(0_usize) += 1;
        let kind = match access.kind {
            AccessKind::Read => "read",
            AccessKind::Write => "write",
        };
        sites.push(json!({
            "path": access.path,
            "kind": kind,
            "class": checked.class,
            "minimum_index": checked.min_index,
            "maximum_index": checked.max_index,
            "minimum_extent_minus_index": checked.min_remaining,
        }));
    }
    Ok(json!({
        "status": "CHECKED_UNDER_EXPLICIT_PREMISES",
        "method": "monotone_integer_endpoints_and_correlated_operand_margin",
        "premises": {
            "capacity_success": {"minimum_input_length": MIN_INPUT, "maximum_input_length": MAX_INPUT},
            "layout_success": {
                "minimum_record_count": 1, "maximum_record_count": MAX_RECORDS,
                "header_length": HEADER_LEN, "record_width": RECORD_WIDTH,
                "input_length": "header_length + record_width * record_count"
            },
            "record_loop": "0 <= record < record_count",
            "checked_stride_success": "offset = header_length + record_width * record",
            "clear_loop": "0 <= clear_cursor < record",
            "unsigned_byte": {"minimum": 0, "maximum": MAX_BYTE}
        },
        "array_extent": ARRAY_LEN,
        "site_count": sites.len(),
        "class_counts": classes,
        "checks": sites,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn access(path: &str, kind: AccessKind, extent: Extent, index: Index) -> Access {
        Access {
            path: path.into(),
            kind,
            extent,
            index,
        }
    }

    #[test]
    fn conditional_bounds_cover_the_last_input_byte_and_array_slot() -> Result<()> {
        let report = check(&[
            access("header", AccessKind::Read, Extent::Input, Index::Header(3)),
            access(
                "operand",
                AccessKind::Read,
                Extent::Input,
                Index::Operand(4),
            ),
            access(
                "byte",
                AccessKind::Read,
                Extent::Array(256),
                Index::OperandByte,
            ),
            access(
                "record",
                AccessKind::Write,
                Extent::Array(256),
                Index::Record,
            ),
            access(
                "clear",
                AccessKind::Write,
                Extent::Array(256),
                Index::ClearCursor,
            ),
            access(
                "last",
                AccessKind::Read,
                Extent::Array(256),
                Index::LastRecord,
            ),
        ])?;
        assert_eq!(report["status"], "CHECKED_UNDER_EXPLICIT_PREMISES");
        assert_eq!(report["site_count"], 6);
        for (site, max, min_margin) in [
            (0, 3, 6),
            (1, 1283, 1),
            (2, 255, 1),
            (3, 255, 1),
            (4, 254, 2),
            (5, 255, 1),
        ] {
            assert_eq!(report["checks"][site]["maximum_index"], max);
            assert_eq!(
                report["checks"][site]["minimum_extent_minus_index"],
                min_margin
            );
        }
        // Independently enumerate every active record to verify the correlated
        // margin used by the endpoint calculation.
        for count in 1..=256 {
            let length = 4 + 5 * count;
            let last = (0..count).map(|record| 4 + 5 * record + 4).max();
            assert_eq!(last, Some(length - 1));
        }
        Ok(())
    }

    #[test]
    fn conditional_bounds_refuse_changed_geometry_and_access_roles() {
        for site in [
            access("header", AccessKind::Read, Extent::Input, Index::Header(9)),
            access(
                "operand",
                AccessKind::Read,
                Extent::Input,
                Index::Operand(5),
            ),
            access(
                "array",
                AccessKind::Read,
                Extent::Array(255),
                Index::LastRecord,
            ),
            access(
                "input_write",
                AccessKind::Write,
                Extent::Input,
                Index::Operand(0),
            ),
            access(
                "clear_read",
                AccessKind::Read,
                Extent::Array(256),
                Index::ClearCursor,
            ),
        ] {
            assert!(check(&[site]).is_err());
        }
        assert!(check(&[]).is_err());
    }
}
