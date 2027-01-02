//! Close the base case of the ordinary validator's record simulation.
//! Entry reads, initialized cells and the backedge are attached to the
//! same shared loan and count used by the dispatch transition checker.

use super::{source_check::CheckedSource, FrameVir, Instruction, Operation, Term};
use crate::{
    canonical_ast::{
        frame_validator::{
            dispatch::transition::CheckedTransitions,
            memory::{AccessKind, Extent, Index},
            vir_prefix::header::{self, HeaderRead},
            ordinary_frame_body_hash,
        },
        BodyType, DirectCall, Expression as E, ScalarBody, ScalarType, portable_frame_capacity,
        portable_frame_layout, portable_frame_signed_read, portable_frame_stride,
        empty_length_contract,
    },
    invalid, Result,
};
use serde::Serialize;

pub const LAW_SOURCE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/frame_entry_composition.lean"
));

const LOOP: &str = "/body/statements/23";
pub(super) const STRIDE_OFFSET: &str = "/body/statements/23/body/5";
pub(crate) fn call_schema() -> [(&'static str, &'static str); 5] {
    [
        ("/body/statements/3/initializer", portable_frame_capacity()),
        ("/body/statements/4/initializer", portable_frame_capacity()),
        ("/body/statements/15/condition/left", portable_frame_layout()),
        ("/body/statements/23/body/3/initializer", portable_frame_stride()),
        ("/body/statements/23/body/6/initializer", portable_frame_signed_read()),
    ]
}

// Paths refine the independent header read schedule with the exact source
// occurrences, including the read that only executes for the Reads mode.
const HEADER_READS: [(u8, &str); 11] = [
    (2, "7/initializer/left"),
    (2, "8/initializer/left/left"),
    (2, "9/initializer/left/left"),
    (2, "10/initializer/left"),
    (2, "11/initializer/left/left/left"),
    (0, "12/condition/left/left/left/left/left"),
    (1, "12/condition/left/left/left/right/left"),
    (2, "12/condition/left/left/right/left/left"),
    (3, "12/condition/left/right/left"),
    (3, "12/condition/right/right/left"),
    (3, "13/initializer"),
];

#[derive(Serialize)]
pub struct CheckedEntryComposition {
    entry: &'static str,
    shared_input: u32,
    header_reads: Vec<u8>,
    layout_edges: usize,
    record_offsets: usize,
    cells_per_array: u64,
    visible_values_at_entry: u64,
    active_scope_at_entry: bool,
    backedge: String,
    exit: String,
    scope: &'static str,
}

fn changed(where_: &str) -> crate::Error {
    invalid(format!("validator entry composition differs at {where_}"))
}

fn require(condition: bool, where_: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(changed(where_))
    }
}

fn check_calls<'a>(actual: impl Iterator<Item = (&'a DirectCall, &'a str)>) -> Result<()> {
    let seen = actual.map(|(call, path)| {
        (
            path,
            call.impl_hash.as_str(),
            call.required_contract_hash.as_str(),
        )
    });
    require(
        seen.eq(call_schema().map(|(path, pin)| (path, pin, empty_length_contract()))),
        "ordered providers",
    )
}

fn check_reads(reads: &[HeaderRead], input: u32) -> Result<Vec<u8>> {
    let mut order = Vec::with_capacity(HEADER_READS.len());
    require(reads.len() == HEADER_READS.len(), "ordered header reads")?;
    for (read, (offset, path)) in reads.iter().zip(HEADER_READS) {
        require(
            read.source_binding == input
                && read.access.kind == AccessKind::Read
                && read.access.extent == Extent::Input
                && read.access.index == Index::Header(offset.into())
                && read.access.path == format!("/body/statements/{path}"),
            "ordered header reads",
        )?;
        order.push(offset);
    }
    let conditional = &reads[9].when;
    require(
        conditional
            .iter()
            .any(|edge| edge.condition == "/body/statements/12/condition/right/left" && edge.value)
            && reads[10].when.as_slice()
                == [header::Branch {
                    condition: "/body/statements/12/condition".into(),
                    value: false,
                }],
        "header short circuit",
    )?;
    Ok(order)
}

fn array_cells(term: &Term<'_>, kind: ScalarType) -> bool {
    let Term::Array { elements } = term else {
        return false;
    };
    elements.len() == 256
        && elements.iter().all(|term| match kind {
            ScalarType::U8 => is_zero(term, ScalarType::U8),
            ScalarType::Bool => matches!(
                term,
                Term::Atom {
                    value: E::Bool { value: false }
                }
            ),
            _ => false,
        })
}

fn is_zero(term: &Term<'_>, kind: ScalarType) -> bool {
    matches!(term, Term::Atom { value: E::Integer { ty, value } } if *ty == kind && value == "0")
}

fn check_initializers(initializers: &[Instruction<'_>], ids: [u32; 7]) -> Result<()> {
    let roles = [
        (ScalarType::U8, true),
        (ScalarType::Bool, true),
        (ScalarType::Usize, false),
        (ScalarType::Usize, false),
        (ScalarType::U8, false),
        (ScalarType::Bool, false),
        (ScalarType::Usize, false),
    ];
    require(initializers.len() == roles.len(), LOOP)?;
    for (i, ((instruction, expected), (kind, array))) in
        initializers.iter().zip(ids).zip(roles).enumerate()
    {
        let path = format!("/body/statements/{}", header::FIRST_STATE + i);
        let Operation::Bind {
            id,
            ty,
            value,
            joins: false,
        } = &instruction.operation
        else {
            return Err(changed(&path));
        };
        let matches = match (array, ty) {
            (
                true,
                BodyType::Array {
                    element,
                    length: 256,
                },
            ) => **element == BodyType::Scalar(kind) && array_cells(value, kind),
            (false, BodyType::Scalar(actual)) if kind == *actual => {
                if kind == ScalarType::Bool {
                    matches!(
                        value,
                        Term::Atom {
                            value: E::Bool { value: false }
                        }
                    )
                } else {
                    is_zero(value, kind)
                }
            }
            _ => false,
        };
        require(
            instruction.source == path && expected == *id && matches,
            &path,
        )?;
    }
    Ok(())
}

/// Relate the actual continuing VIR offset to the chunk used by the frame
/// grammar. The input extent comes from the checked layout survivor.
pub(super) fn check_record_offset(
    length: i128,
    count: i128,
    index: i128,
    offset: i128,
) -> Result<()> {
    require(
        (1..=256).contains(&count)
            && (0..count).contains(&index)
            && length == 4 + 5 * count
            && offset == 4 + 5 * index
            && offset + 4 < length,
        STRIDE_OFFSET,
    )
}

pub(super) fn offset_binding(instruction: &Instruction<'_>) -> Result<u32> {
    let Operation::Bind {
        id,
        ty: BodyType::Scalar(ScalarType::Usize),
        value:
            Term::Convert {
                source: ScalarType::I32,
                target: ScalarType::Usize,
                ..
            },
        joins: false,
    } = &instruction.operation
    else {
        return Err(changed(STRIDE_OFFSET));
    };
    require(instruction.source == STRIDE_OFFSET, STRIDE_OFFSET)?;
    Ok(*id)
}

impl FrameVir<'_> {
    /// Check ordered occurrences against the same proof premises at
    /// provider resolution and when composing the entry evidence.
    pub fn check_call_order(&self) -> Result<()> {
        check_calls(self.calls())
    }


    /// Pair the initial dense state with empty reference visibility and
    /// attach the checked transition and final-exit sites to that state.
    pub fn check_entry_composition(
        &self,
        body: &ScalarBody,
        source: &CheckedSource,
        transitions: &CheckedTransitions,
    ) -> Result<CheckedEntryComposition> {
        require(body.body_hash()? == ordinary_frame_body_hash(), LOOP)?;
        self.check_call_order()?;
        super::check_entry_deductions(source)?;
        let header = header::project_header(body)?;
        let shared_input = header.capacity.extent.argument;
        let reads = check_reads(&header.reads, shared_input)?;
        let [kinds, mutable, start, end, closer, saw_exit, ordinal, count] =
            transitions.entry_bindings();
        require(
            count == header.count.result_binding
                && count == self.state.record.bound
                && ordinal == self.state.record.counter
                && start == self.state.clearing.counter
                && kinds == self.state.arrays[0].binding
                && mutable == self.state.arrays[1].binding,
            LOOP,
        )?;
        let [prefix @ .., record, exit] = self.entry.as_slice() else {
            return Err(changed(LOOP));
        };
        require(
            record.source == LOOP && exit.source == self.dispatch.final_return,
            LOOP,
        )?;
        check_initializers(
            prefix
                .get(header::FIRST_STATE..)
                .ok_or_else(|| changed(LOOP))?,
            [kinds, mutable, start, end, closer, saw_exit, ordinal],
        )?;
        // Every continuing prefix reaches both arrays and the closed block;
        // record_entries counts geometry checks with concrete source offsets
        // whose record bodies reached dispatch.
        Ok(CheckedEntryComposition {
            entry: LOOP,
            shared_input,
            header_reads: reads,
            layout_edges: source.layout_points.len(),
            record_offsets: source.record_entries,
            cells_per_array: 256,
            visible_values_at_entry: 0,
            active_scope_at_entry: false,
            backedge: self.state.record.step.clone(),
            exit: exit.source.clone(),
            scope: "typed source entry and reachable record simulation under the checked provider relations",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::frame_validator::memory::{Access, AccessKind, Extent};

    #[test]
    fn entry_cells_must_exist_and_start_invisible() {
        let u8_array = BodyType::Array {
            element: Box::new(BodyType::Scalar(ScalarType::U8)),
            length: 256,
        };
        let bool_array = BodyType::Array {
            element: Box::new(BodyType::Scalar(ScalarType::Bool)),
            length: 256,
        };
        let size = BodyType::Scalar(ScalarType::Usize);
        let byte = BodyType::Scalar(ScalarType::U8);
        let bit = BodyType::Scalar(ScalarType::Bool);
        let zero_byte = E::Integer {
            ty: ScalarType::U8,
            value: "0".into(),
        };
        let zero_size = E::Integer {
            ty: ScalarType::Usize,
            value: "0".into(),
        };
        let no = E::Bool { value: false };
        let yes = E::Bool { value: true };
        let scalar = |value| Term::Atom { value };
        let array = |value| Term::Array {
            elements: std::iter::repeat_with(|| scalar(value)).take(256).collect(),
        };
        let initialise = |i, ty, value| Instruction {
            source: format!("/body/statements/{}", header::FIRST_STATE + i),
            operation: Operation::Bind {
                id: i as u32 + 13,
                ty,
                value,
                joins: false,
            },
        };
        let mut entry = [
            initialise(0, &u8_array, array(&zero_byte)),
            initialise(1, &bool_array, array(&no)),
            initialise(2, &size, scalar(&zero_size)),
            initialise(3, &size, scalar(&zero_size)),
            initialise(4, &byte, scalar(&zero_byte)),
            initialise(5, &bit, scalar(&no)),
            initialise(6, &size, scalar(&zero_size)),
        ];
        let ids = [13, 14, 15, 16, 17, 18, 19];
        assert!(check_initializers(&entry, ids).is_ok());
        assert!(check_initializers(&entry[1..], ids).is_err());
        let Operation::Bind {
            value: Term::Array { elements },
            ..
        } = &mut entry[1].operation
        else {
            panic!("mutable array fixture");
        };
        elements[255] = scalar(&yes);
        assert!(check_initializers(&entry, ids).is_err());
        entry[1] = initialise(1, &bool_array, array(&no));
        let wrong = E::Integer {
            ty: ScalarType::U8,
            value: "105".into(),
        };
        let Operation::Bind {
            value: Term::Array { elements },
            ..
        } = &mut entry[0].operation
        else {
            panic!("kind array fixture");
        };
        elements[0] = scalar(&wrong);
        assert!(check_initializers(&entry, ids).is_err());
    }

    #[test]
    fn count_and_offset_stay_tied_to_original_extent() {
        assert!(check_record_offset(9, 1, 0, 4).is_ok());
        assert!(check_record_offset(1284, 256, 255, 1279).is_ok());
        assert!(check_record_offset(1284, 255, 255, 1279).is_err());
        assert!(check_record_offset(14, 2, 1, 4).is_err());
        assert!(check_record_offset(15, 2, 1, 9).is_err());
        assert!(check_record_offset(9, 1, 1, 9).is_err());
    }

    #[test]
    fn reordered_reads_and_substituted_provider_pins_fail() {
        let mut reads: Vec<_> = HEADER_READS
            .into_iter()
            .map(|(index, path)| HeaderRead {
                source_binding: 0,
                access: Access {
                    path: format!("/body/statements/{path}"),
                    kind: AccessKind::Read,
                    extent: Extent::Input,
                    index: Index::Header(index.into()),
                },
                when: Vec::new(),
            })
            .collect();
        reads[9].when.push(header::Branch {
            condition: "/body/statements/12/condition/right/left".into(),
            value: true,
        });
        reads[10].when.push(header::Branch {
            condition: "/body/statements/12/condition".into(),
            value: false,
        });
        assert!(check_reads(&reads, 0).is_ok());
        reads.swap(5, 6);
        assert!(check_reads(&reads, 0).is_err());
        reads.swap(5, 6);
        reads[9].when[0].value = false;
        assert!(check_reads(&reads, 0).is_err());

        let mut calls: Vec<_> = call_schema()
            .into_iter()
            .map(|(path, pin)| {
                (
                    DirectCall {
                        impl_hash: pin.into(),
                        required_contract_hash: empty_length_contract().into(),
                    },
                    path,
                )
            })
            .collect();
        let check = |calls: &[(DirectCall, &str)]| {
            check_calls(calls.iter().map(|(call, path)| (call, *path)))
        };
        assert!(check(&calls).is_ok());
        calls[3].0.impl_hash = portable_frame_signed_read().into();
        assert!(check(&calls).is_err());
        calls[3].0.impl_hash = portable_frame_stride().into();
        calls[4].0.required_contract_hash = "0".repeat(64);
        assert!(check(&calls).is_err());
    }
}
