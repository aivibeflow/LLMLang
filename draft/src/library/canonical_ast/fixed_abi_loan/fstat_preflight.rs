//! Test-only preflight over the matched archive and exact unbound layout.

use super::super::wire::{Register, TargetAbi};
use super::{Candidate, SyscallAdapter};

#[path = "mode_guard.rs"]
mod mode_guard;
use crate::canonical_ast::syscall_adapter::{Integer, Transfer, Word};
use crate::canonical_ast::{ArgumentRole, DirectCall, ScalarType};
use crate::structure_layout::{admit_unified_structure_rows, fixed_array_layout_tests};
use crate::{invalid, Package, Result, Tables};
use serde_json::{json, Value};
use syn::{parse_quote, Expr};

const CALLER: &str = "3ee9d60d9bc755e416bb90c2cb7aa370f359e599c55cef3a140342782e929449";
const WRAPPER: &str = "507db3c4e002153baf031401628a6fa66a0e0d43c55492db6bdc7b15111ba93f";
const RAW: &str = "19658493cb4c10f2de01323bd32426b74f36e3e869b080e9de3f50b26b3fded7";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const CALLER_EDGE: &str = "79dee78d10f3fb340c8da34105479e61c6c8158fbd9bd8115cef2dace2caec99";
const RAW_EDGE: &str = "ae2d73d5c40c185dcc55d1bdd430d6e0d3851df960351acf14ad83d28fce1760";
const STAT_TYPE: &str = "c8b0e534d0afe8766c7d85b3cdc089ed2bee2b91bfd6657302cb14e12655107d";
const STAT_LAYOUT: &str = "68367ac96f43012661292c3326aee71c5bb4b6d3fbec2afdcb09dc17363e2df2";

fn receipt_matches(row: &Value, expected: (&str, &str, &str, &str)) -> bool {
    let (obligation, caller, callee, context) = expected;
    row["kind"] == "call_compatibility"
        && row["obligation_hash"] == obligation
        && row["caller_impl_hash"] == caller
        && row["callee_impl_hash"] == callee
        && row["caller_required_contract_hash"] == CONTRACT
        && row["verification_context_hash"] == context
}

/// Check the output argument without adding a selected binding or an executable
/// call. The archive candidate preserves the observed lexical loan. Its model
/// explicitly assumes completeness of the supplied ambient origins.
fn preflight(
    candidate: &Candidate,
    adapter: &SyscallAdapter,
    layout_tables: &Tables,
    type_hash: &str,
    receipts: [&Value; 2],
    lowered_address: &Expr,
) -> Result<Value> {
    if !receipt_matches(
        receipts[0],
        (
            CALLER_EDGE,
            CALLER,
            WRAPPER,
            "35c17fd217ac2715ca529f27f09a4aabdba963c4fe773e9bff9b28995dcfee99",
        ),
    ) || !receipt_matches(
        receipts[1],
        (
            RAW_EDGE,
            WRAPPER,
            RAW,
            "63a42a220eb38ffe778cc72927143746e8cd00d6f8294c0e28ac8ab8c599552b",
        ),
    ) || adapter.call != candidate.raw_requirement
    {
        return Err(invalid(
            "fstat preflight requires both exact archived call receipts",
        ));
    }
    let words = adapter.words.as_slice();
    if !matches!(words, [
        Word::Integer { parameter: 0, source: Integer::U32 },
        Word::Pointer { parameter: 1, mutable: true, nullable: false, pointee },
        Word::Zero, Word::Zero, Word::Zero, Word::Zero,
    ] if pointee.0 == "stat")
        || adapter.number_operand != 5
        || adapter.transfer != Transfer::Return
    {
        return Err(invalid(
            "fstat preflight requires the two native arguments and four zero pads",
        ));
    }

    let layouts = admit_unified_structure_rows(layout_tables)?;
    let selected = layout_tables["structure_types"]
        .get(type_hash)
        .ok_or_else(|| invalid("fstat preflight requires a staged exact layout candidate"))?;
    if type_hash != STAT_TYPE
        || selected["layout_hash"] != STAT_LAYOUT
        || !layout_tables["structure_bindings"].is_empty()
    {
        return Err(invalid(
            "fstat preflight requires the original unbound UAPI-shaped stat type",
        ));
    }
    let geometry = layouts[STAT_LAYOUT].geometry();
    candidate.address.check_lowered(lowered_address)?;
    let loan = candidate.address.operand();
    if loan.role != ArgumentRole::Exclusive
        || loan.offset_bytes != 0
        || loan.origin != candidate.geometry.origin
        || candidate.geometry.syscall != 5
        || candidate.geometry.parameter != 1
        || candidate.geometry.element != ScalarType::U64
        || candidate.geometry.count != 18
        || geometry.size != candidate.geometry.capacity_bytes
        || geometry.alignment != candidate.geometry.natural_alignment_bytes
    {
        return Err(invalid(
            "fstat preflight requires the matching whole local exclusive array",
        ));
    }

    // Linux arch/x86/entry/entry_64.S lists the six registers excluding RAX.
    // Raw word 1 is the fixed pointer. It is also slot 2 when RAX is listed.
    let raw_argument = usize::from(candidate.geometry.parameter);
    if TargetAbi::LinuxX86_64Lp64Syscall.argument_register(raw_argument) != Some(Register::Rsi) {
        return Err(invalid("fstat output must reach RSI without a count word"));
    }
    Ok(json!({
        "scope": "ARCHIVED_SOURCE_CORRESPONDENCE",
        "status": "REFUSED_MISSING_ACTIVE_PROVIDER_PREMISE",
        "archived_caller_obligation": CALLER_EDGE,
        "archived_primitive_obligation": RAW_EDGE,
        "layout_candidate": { "type_hash": STAT_TYPE, "layout_hash": STAT_LAYOUT },
        "syscall_number": 5,
        "output": {
            "raw_argument": raw_argument, "register": "rsi",
            "capacity_bytes": geometry.size, "alignment_bytes": geometry.alignment,
            "local_origin": candidate.geometry.origin.0, "offset_bytes": 0,
            "role": "exclusive", "full_live_loan_list": "CONDITIONAL",
        },
    }))
}

pub(super) fn assert_archive_controls(
    candidate: &Candidate,
    adapter: &SyscallAdapter,
    stdlib: &Package,
    syscalls: &Package,
    source: &str,
    calls: &[DirectCall; 4],
) -> Result<()> {
    let caller = &stdlib.tables["verification_obligations"][CALLER_EDGE];
    let raw = &syscalls.tables["verification_obligations"][RAW_EDGE];
    let (layouts, type_hash) = fixed_array_layout_tests::linux_stat_layout_candidate()?;
    let address = candidate.address.lower()?;
    let receipts = [caller, raw];
    let report = preflight(candidate, adapter, &layouts, &type_hash, receipts, &address)?;
    assert_eq!(report["status"], "REFUSED_MISSING_ACTIVE_PROVIDER_PREMISE");
    let exact_layouts = admit_unified_structure_rows(&layouts)?;
    mode_guard::assert_archive_and_mutations(source, calls, &exact_layouts[STAT_LAYOUT])?;
    assert_eq!(
        report["output"],
        json!({
            "raw_argument": 1, "register": "rsi", "capacity_bytes": 144, "alignment_bytes": 8,
            "local_origin": 5, "offset_bytes": 0, "role": "exclusive", "full_live_loan_list": "CONDITIONAL",
        })
    );

    let mut stale = raw.clone();
    stale["verification_context_hash"] = json!("ef".repeat(32));
    assert!(preflight(
        candidate,
        adapter,
        &layouts,
        &type_hash,
        [caller, &stale],
        &address
    )
    .is_err());
    assert!(preflight(
        candidate,
        adapter,
        &layouts,
        &type_hash,
        [raw, caller],
        &address
    )
    .is_err());
    let mut count = adapter.clone();
    count.words[2] = Word::Integer {
        parameter: 0,
        source: Integer::U32,
    };
    assert!(preflight(candidate, &count, &layouts, &type_hash, receipts, &address).is_err());
    let mut stale_layout = layouts.clone();
    stale_layout
        .get_mut("structure_layouts")
        .unwrap()
        .get_mut(STAT_LAYOUT)
        .unwrap()["layout_descriptor"]["alignment"] = json!(4);
    assert!(preflight(
        candidate,
        adapter,
        &stale_layout,
        &type_hash,
        receipts,
        &address
    )
    .is_err());
    assert!(preflight(
        candidate,
        adapter,
        &layouts,
        &"ee".repeat(32),
        receipts,
        &address
    )
    .is_err());
    let shifted =
        parse_quote!(((&mut metadata) as *mut [u64; 18] as *mut u8).wrapping_add(8) as usize);
    assert!(preflight(candidate, adapter, &layouts, &type_hash, receipts, &shifted).is_err());
    Ok(())
}
