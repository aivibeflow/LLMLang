//! The checked U8 prefix rewrite used by the bootstrap compiler.
use super::{
    BodyType, BorrowRole, Comparison, Expression as E, OwnerBorrow, OwnerKind,
    PackageCall, PackageCallSignature, ScalarBody, ScalarType, Statement as S,
};

pub const SIGNATURE: &str =
    "(source: ByteSlice, implementation: ByteSlice, contract: ByteSlice) -> ByteVec";

/// Check the complete operation, including the guard that proves both ranges.
/// The provider requirement is still exact and the selected implementation is
/// checked in the server's target graph.
pub fn requirements(body: &ScalarBody) -> Option<(&PackageCall, &PackageCall)> {
    let [_, _, _, S::Let { initializer: E::PackageCall { reference: clone, .. }, .. },
        S::Discard { value: E::PackageCall { reference: append, .. } }, ..] =
        body.statements.as_slice()
    else {
        return None;
    };
    (*body == from_requirements(clone, append)?).then_some((clone, append))
}

/// Reconstruct the closed body from its two semantic requirements.
/// Selected provider implementations remain in the package graph.
pub(crate) fn from_requirements(clone: &PackageCall, append: &PackageCall) -> Option<ScalarBody> {
    if clone.qualified_interface != "stdlib.to_vec" || append.qualified_interface != "stdlib.extend_from_slice" {
        return None;
    }
    let clone_signature = PackageCallSignature::byte_vector(clone).ok()?;
    let append_signature = PackageCallSignature::byte_vector(append).ok()?;
    let byte = Box::new(BodyType::Scalar(ScalarType::U8));
    let slice = BodyType::Sequence { role: BorrowRole::Shared, element: byte.clone() };
    let vector = BodyType::Owner { element: byte, kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned };
    let binding = |id| Box::new(E::Binding { id });
    let bytes = |bytes: &[u8]| E::ByteString { length: bytes.len() as u64, bytes: bytes.to_vec() };
    let clone_literal = |input: &[u8]| E::PackageCall {
        reference: clone.clone(), signature: clone_signature.clone(), arguments: vec![bytes(input)],
    };
    let mut statements = vec![
        S::Let { id: 3, ty: slice.clone(), initializer: bytes(b"pub fn scalar") },
        S::Let { id: 4, ty: BodyType::Scalar(ScalarType::Usize),
            initializer: E::SliceLen { operand: binding(3) } },
        S::If {
            condition: E::LogicalOr {
                left: Box::new(E::Compare {
                    operator: Comparison::LessOrEqual,
                    left: Box::new(E::SliceLen { operand: binding(0) }),
                    right: binding(4),
                }),
                right: Box::new(E::Compare {
                    operator: Comparison::NotEqual,
                    left: Box::new(E::RangeSlice {
                        base: binding(0),
                        start: Box::new(E::Integer { ty: ScalarType::Usize, value: "0".into() }),
                        end: Some(binding(4)),
                    }),
                    right: binding(3),
                }),
            },
            then_branch: vec![S::Return { value: clone_literal(b"") }],
            else_branch: vec![],
        },
        S::Let { id: 5, ty: vector.clone(), initializer: clone_literal(b"fn pinned_") },
    ];
    for input in [
        *binding(1), bytes(b"_"), *binding(2),
        E::RangeSlice { base: binding(0), start: binding(4), end: None },
    ] {
        statements.push(S::Discard { value: E::PackageCall {
            reference: append.clone(), signature: append_signature.clone(), arguments: vec![*binding(5), input],
        } });
    }
    statements.push(S::Return { value: *binding(5) });
    Some(ScalarBody {
        callable_form: Default::default(), callable_kind: Default::default(),
        parameters: vec![slice; 3], result: vector, statements,
    })
}
