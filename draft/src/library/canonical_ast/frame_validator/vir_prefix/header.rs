//! Structural reads and control flow in the ordinary validator's fixed header.

use super::{false_rejection, project_capacity, CapacityPrefix, CAPACITY_END};
use crate::{
    canonical_ast::{
        frame_validator::memory::{Access, AccessKind, Extent, Index},
        ArgumentRole, BodyType, CheckedArithmetic, Comparison, ConversionMode, DirectCall,
        DirectCallSignature, Expression as E, ScalarBody, ScalarType, Statement as S,
        ACTIVE_BOOTSTRAP_FRAME_LAYOUT, BOOTSTRAP_LENGTH_CONTRACT,
    },
    invalid, Result,
};
use serde::Serialize;
use std::collections::BTreeSet;

const REJECTION: usize = 12;
const ARITY: usize = 13;
const COUNT: usize = 14;
pub const LAYOUT: usize = 15;
pub const FIRST_STATE: usize = LAYOUT + 1;

#[derive(Debug, Serialize)]
pub struct HeaderPrefix {
    pub capacity: CapacityPrefix,
    pub reads: Vec<HeaderRead>,
    pub entry_guards: [Branch; 3],
    pub header_rejection: Branch,
    pub arity_binding: u32,
    pub count: Count,
    pub layout: LayoutDecision,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Branch {
    /// A predicate that must evaluate to this value before the read executes.
    pub condition: String,
    pub value: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeaderRead {
    pub access: Access,
    pub source_binding: u32,
    /// Extra predecessors after the common length and capacity guards.
    pub when: Vec<Branch>,
}

#[derive(Debug, Serialize)]
pub struct Count {
    pub statement: usize,
    pub result_binding: u32,
    pub length_binding: u32,
    pub scalar: ScalarType,
    pub checked_subtract: u64,
    pub checked_divide: u64,
}

/// The typed operands of the exact layout call, in source order.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LayoutArgument {
    SharedInput {
        binding: u32,
    },
    CountConversion {
        binding: u32,
        source: ScalarType,
        target: ScalarType,
        mode: ConversionMode,
    },
}

#[derive(Debug, Serialize)]
pub struct LayoutRejection {
    pub condition: String,
    pub comparison: Comparison,
    pub expected_result: i32,
    pub on_true_return: String,
    pub returns: bool,
    pub fallthrough: Branch,
}

/// Exact layout call structure. Call behavior and conversion safety belong
/// to the independent provider and caller proofs.
#[derive(Debug, Serialize)]
pub struct LayoutDecision {
    pub call_path: String,
    pub reference: DirectCall,
    pub signature: DirectCallSignature,
    pub arguments: [LayoutArgument; 2],
    pub rejection: LayoutRejection,
}

/// Inspect the exact header and its first layout decision. This records
/// possible read occurrences and the source conditions on their evaluation.
pub fn project_header(body: &ScalarBody) -> Result<HeaderPrefix> {
    use ScalarType::{Bool, Usize, U8};
    let capacity = project_capacity(body)?;
    let fail = || invalid("unsupported ordinary validator header");
    let [wide, storage, loops, reads_mode, guards, rejection, arity, count, layout] = body
        .statements
        .get(CAPACITY_END..=LAYOUT)
        .ok_or_else(fail)?
    else {
        return Err(fail());
    };
    let [(wide_id, wide_expression), (storage_id, storage_expression), (loops_id, loops_expression), (reads_id, reads_expression), (guards_id, guards_expression), (arity_id, arity_expression), (count_id, count_expression)] = [
        typed_let(wide, Bool)?,
        typed_let(storage, Bool)?,
        typed_let(loops, Bool)?,
        typed_let(reads_mode, Bool)?,
        typed_let(guards, Bool)?,
        typed_let(arity, U8)?,
        typed_let(count, Usize)?,
    ];
    let input = capacity.extent.argument;
    let length = capacity.extent.length_binding;
    let bindings = [
        input,
        1,
        length,
        capacity.extent.narrowed_binding,
        capacity.calls[0].result_binding,
        capacity.calls[1].result_binding,
        wide_id,
        storage_id,
        loops_id,
        reads_id,
        guards_id,
        arity_id,
        count_id,
    ];
    if bindings.into_iter().collect::<BTreeSet<_>>().len() != bindings.len() {
        return Err(fail());
    }
    let at = |offset| E::Index {
        base: Box::new(binding(input)),
        index: Box::new(integer(Usize, offset)),
    };
    let byte_test = |offset, operator, value| compare(operator, at(offset), integer(U8, value));
    use Comparison::{Equal, Greater, NotEqual};
    let mode = |value| byte_test(2, Equal, value);
    let mode_tests = [
        mode(b'W'),
        or(mode(b'B'), binding(wide_id)),
        or(mode(b'L'), binding(storage_id)),
        mode(b'R'),
        or(or(mode(b'X'), binding(loops_id)), binding(reads_id)),
    ];
    let modes = [
        wide_expression,
        storage_expression,
        loops_expression,
        reads_expression,
        guards_expression,
    ];
    if modes.into_iter().ne(mode_tests.iter()) || *arity_expression != at(3) {
        return Err(fail());
    }
    let rejection = false_rejection(rejection).ok_or_else(fail)?;
    let header_test = or(
        or(
            or(
                or(byte_test(0, NotEqual, b'L'), byte_test(1, NotEqual, b'S')),
                and(
                    byte_test(2, NotEqual, b'1'),
                    E::LogicalNot {
                        operand: Box::new(binding(guards_id)),
                    },
                ),
            ),
            byte_test(3, Greater, 2),
        ),
        and(binding(reads_id), byte_test(3, NotEqual, 2)),
    );
    let checked = |operator, left, divisor| E::CheckedArithmetic {
        operator,
        left: Box::new(left),
        right: Box::new(integer(Usize, divisor)),
    };
    let layout = project_layout(layout, input, count_id).ok_or_else(fail)?;
    if *rejection != header_test
        || *count_expression
            != checked(
                CheckedArithmetic::Divide,
                checked(CheckedArithmetic::Subtract, binding(length), 4),
                5,
            )
    {
        return Err(fail());
    }

    let mut reads = Vec::with_capacity(11);
    for (offset, expression) in modes.into_iter().enumerate() {
        read_sites(
            expression,
            &path(CAPACITY_END + offset, "initializer"),
            input,
            &[],
            &mut reads,
        )?;
    }
    let header_rejection = Branch {
        condition: path(REJECTION, "condition"),
        value: false,
    };
    read_sites(
        rejection,
        &header_rejection.condition,
        input,
        &[],
        &mut reads,
    )?;
    read_sites(
        arity_expression,
        &path(ARITY, "initializer"),
        input,
        std::slice::from_ref(&header_rejection),
        &mut reads,
    )?;
    let entry_guards = [
        1,
        capacity.calls[0].rejection.statement,
        capacity.calls[1].rejection.statement,
    ]
    .map(|statement| Branch {
        condition: path(statement, "condition"),
        value: false,
    });
    Ok(HeaderPrefix {
        capacity,
        reads,
        entry_guards,
        header_rejection,
        arity_binding: arity_id,
        count: Count {
            statement: COUNT,
            result_binding: count_id,
            length_binding: length,
            scalar: Usize,
            checked_subtract: 4,
            checked_divide: 5,
        },
        layout,
    })
}

fn typed_let(statement: &S, scalar: ScalarType) -> Result<(u32, &E)> {
    match statement {
        S::Let {
            id,
            ty: BodyType::Scalar(ty),
            initializer,
        } if *ty == scalar => Ok((*id, initializer)),
        _ => Err(invalid("ordinary validator header binding changed type")),
    }
}

/// Project the layout decision for the expected input and count bindings.
pub fn project_layout(statement: &S, input: u32, count: u32) -> Option<LayoutDecision> {
    use ScalarType::{Usize, I32, U8};
    let E::Compare {
        operator: Comparison::NotEqual,
        left,
        right,
    } = false_rejection(statement)?
    else {
        return None;
    };
    let E::DirectCall {
        reference,
        signature:
            signature @ DirectCallSignature::Borrowed {
                parameters,
                argument_roles,
                result,
            },
        arguments,
    } = left.as_ref()
    else {
        return None;
    };
    if reference.impl_hash != ACTIVE_BOOTSTRAP_FRAME_LAYOUT
        || reference.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
        || argument_roles != &[ArgumentRole::Shared, ArgumentRole::Value]
        || parameters.as_slice()
            != [
                BodyType::Sequence {
                    element: Box::new(BodyType::Scalar(U8)),
                    role: crate::canonical_ast::BorrowRole::Shared,
                },
                BodyType::Scalar(I32),
            ]
        || *result != BodyType::Scalar(I32)
        || arguments.as_slice()
            != [
                binding(input),
                E::IntegerConversion {
                    source: Usize,
                    target: I32,
                    mode: ConversionMode::Proof,
                    operand: Box::new(binding(count)),
                },
            ]
        || **right != integer(I32, 1)
    {
        return None;
    }
    let condition = path(LAYOUT, "condition");
    Some(LayoutDecision {
        call_path: path(LAYOUT, "condition/left"),
        reference: reference.clone(),
        signature: signature.clone(),
        arguments: [
            LayoutArgument::SharedInput { binding: input },
            LayoutArgument::CountConversion {
                binding: count,
                source: Usize,
                target: I32,
                mode: ConversionMode::Proof,
            },
        ],
        rejection: LayoutRejection {
            condition: condition.clone(),
            comparison: Comparison::NotEqual,
            expected_result: 1,
            on_true_return: path(LAYOUT, "then_branch/0"),
            returns: false,
            fallthrough: Branch {
                condition,
                value: false,
            },
        },
    })
}

/// Walk the already matched expressions in language evaluation order.
fn read_sites(
    expr: &E,
    path: &str,
    input: u32,
    when: &[Branch],
    out: &mut Vec<HeaderRead>,
) -> Result<()> {
    match expr {
        E::LogicalAnd { left, right } | E::LogicalOr { left, right } => {
            let left_path = format!("{path}/left");
            read_sites(left, &left_path, input, when, out)?;
            let mut on_right = when.to_vec();
            on_right.push(Branch {
                condition: left_path,
                value: matches!(expr, E::LogicalAnd { .. }),
            });
            read_sites(right, &format!("{path}/right"), input, &on_right, out)?;
        }
        E::Compare { left, right, .. } => {
            read_sites(left, &format!("{path}/left"), input, when, out)?;
            read_sites(right, &format!("{path}/right"), input, when, out)?;
        }
        E::LogicalNot { operand } => {
            read_sites(operand, &format!("{path}/operand"), input, when, out)?
        }
        E::Index { base, index } => {
            let fail = || invalid("ordinary header read changed input or index");
            let E::Integer {
                ty: ScalarType::Usize,
                value,
            } = index.as_ref()
            else {
                return Err(fail());
            };
            if **base != binding(input) {
                return Err(fail());
            }
            out.push(HeaderRead {
                access: Access {
                    path: path.into(),
                    kind: AccessKind::Read,
                    extent: Extent::Input,
                    index: Index::Header(value.parse().map_err(|_| fail())?),
                },
                source_binding: input,
                when: when.to_vec(),
            });
        }
        E::Binding { .. }
        | E::Integer {
            ty: ScalarType::U8, ..
        } => {}
        _ => {
            return Err(invalid(
                "ordinary header read order uses an unsupported expression",
            ))
        }
    }
    Ok(())
}

fn path(statement: usize, expression: &str) -> String {
    format!("/body/statements/{statement}/{expression}")
}

fn binding(id: u32) -> E {
    E::Binding { id }
}

fn integer(ty: ScalarType, value: u8) -> E {
    E::Integer {
        ty,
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

fn or(left: E, right: E) -> E {
    E::LogicalOr {
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn and(left: E, right: E) -> E {
    E::LogicalAnd {
        left: Box::new(left),
        right: Box::new(right),
    }
}
