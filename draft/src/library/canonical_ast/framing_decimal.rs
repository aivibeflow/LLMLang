//! Typed projection of the shipped framing decimal emitter.
use super::{
    source_rewrite::{assign, bind, branch, byte, comparison, index, integer, local},
    BodyType, BorrowRole, CheckedArithmetic, Comparison, ConversionMode, Expression as E,
    OwnerBorrow, OwnerKind, PackageCall, PackageCallSignature, Place, ScalarBody, ScalarType,
    Statement as S, TEMPORARY_ID_BASE,
};
use crate::{invalid, Result};

pub const SIGNATURE: &str = "(value: U64, signed: Bool, prefix: ByteSlice) -> ByteVec";

pub(crate) fn project(clone: &PackageCall, push: &PackageCall) -> Result<ScalarBody> {
    use CheckedArithmetic::{Add, Divide, Remainder, Subtract};
    use Comparison::{Equal, NotEqual};

    if crate::canonical_ast::ByteVectorOperation::resolve(clone).ok() != Some(crate::canonical_ast::ByteVectorOperation::Clone)
        || crate::canonical_ast::ByteVectorOperation::resolve(push).ok() != Some(crate::canonical_ast::ByteVectorOperation::Push)
    {
        return Err(invalid(
            "framing decimal requires the exact vector clone and push",
        ));
    }
    let clone_type = PackageCallSignature::byte_vector(clone)?;
    let push_type = PackageCallSignature::byte_vector(push)?;
    let scalar = BodyType::Scalar;
    let vector = BodyType::Owner {
        element: Box::new(scalar(ScalarType::U8)),
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    };
    let slice = BodyType::Sequence {
        element: Box::new(scalar(ScalarType::U8)),
        role: BorrowRole::Shared,
    };
    let word = |value: u64| E::Integer {
        ty: ScalarType::U64,
        value: value.to_string(),
    };
    let arithmetic = |operator, left, right| E::CheckedArithmetic {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    };
    let tmp = |initializer| S::TempLet {
        id: TEMPORARY_ID_BASE,
        ty: scalar(ScalarType::U64),
        initializer,
    };
    let push_byte = |value| S::Discard {
        value: E::PackageCall {
            reference: push.clone(),
            signature: push_type.clone(),
            arguments: vec![bind(3), value],
        },
    };
    let exit_when = |condition| branch(condition, vec![S::Break]);
    let digit = E::IntegerConversion {
        source: ScalarType::U64,
        target: ScalarType::U8,
        mode: ConversionMode::Proof,
        operand: Box::new(arithmetic(Remainder, bind(4), word(10))),
    };
    // The signed branch shifts before incrementing, so magnitude never
    // exceeds U64::MAX. Each digit lies in 0..=9. After k steps used=k
    // and magnitude is the starting magnitude divided by 10^k. Since
    // U64::MAX < 10^20, the first loop exits by its twentieth write.
    // The second loop tests nonzero before decrementing and reads only
    // the prefix initialized by the first loop, in reverse order.
    let statements = vec![
        local(
            3,
            vector.clone(),
            E::PackageCall {
                reference: clone.clone(),
                signature: clone_type,
                arguments: vec![bind(2)],
            },
        ),
        S::If {
            condition: bind(1),
            then_branch: vec![tmp(E::WordShift {
                left_shift: false,
                operand: Box::new(bind(0)),
                count: 1,
            })],
            else_branch: vec![tmp(bind(0))],
        },
        local(4, scalar(ScalarType::U64), bind(TEMPORARY_ID_BASE)),
        branch(
            E::LogicalAnd {
                left: Box::new(bind(1)),
                right: Box::new(comparison(
                    NotEqual,
                    E::BitwiseAnd {
                        left: Box::new(bind(0)),
                        right: Box::new(word(1)),
                    },
                    word(0),
                )),
            },
            vec![
                push_byte(byte(b'-')),
                assign(4, arithmetic(Add, bind(4), word(1))),
            ],
        ),
        local(
            5,
            BodyType::Array {
                element: Box::new(scalar(ScalarType::U8)),
                length: 20,
            },
            E::ArrayLiteral {
                length: 20,
                elements: vec![byte(0); 20],
            },
        ),
        local(6, scalar(ScalarType::Usize), integer(0)),
        S::Loop {
            body: vec![
                S::Assign {
                    place: Place::Element {
                        base: Box::new(bind(5)),
                        index: Box::new(bind(6)),
                    },
                    value: arithmetic(Add, byte(b'0'), digit),
                },
                assign(6, arithmetic(Add, bind(6), integer(1))),
                assign(4, arithmetic(Divide, bind(4), word(10))),
                exit_when(comparison(Equal, bind(4), word(0))),
            ],
        },
        S::Loop {
            body: vec![
                exit_when(comparison(Equal, bind(6), integer(0))),
                assign(6, arithmetic(Subtract, bind(6), integer(1))),
                push_byte(index(5, 6)),
            ],
        },
        S::Return { value: bind(3) },
    ];
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![scalar(ScalarType::U64), scalar(ScalarType::Bool), slice],
        result: vector,
        statements,
    })
}
