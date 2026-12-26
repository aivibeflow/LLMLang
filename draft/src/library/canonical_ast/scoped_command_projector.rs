//! Typed branch for an exact scoped projector's Rust source.
use super::{
    row_projector::checked_fields_at,
    source_rewrite::{bind, branch, byte, comparison, literal, local},
    BodyType, BorrowRole, Comparison, DirectCall, DirectCallSignature, Expression as E,
    OwnerBorrow, OwnerKind, PackageCall, PackageCallSignature, ScalarBody, ScalarType,
    Statement as S, TEMPORARY_ID_BASE,
};
use crate::{invalid, Result};

/// Exact source and native data authenticated by the scoped command branch.
pub struct ScopedProjector {
    pub implementation: Vec<u8>,
    pub signature: Vec<u8>,
    pub contract: Vec<u8>,
    pub canonical_body: Vec<u8>,
    pub links: Vec<u8>,
    pub rust: Vec<u8>,
    pub bounded_rust: Option<Vec<u8>>,
    pub fallback: DirectCall,
    pub field: DirectCall,
}

pub(crate) fn project(source: &ScopedProjector, clone: &PackageCall) -> Result<ScalarBody> {
    use Comparison::NotEqual;
    let is_hash =
        |value: &[u8]| std::str::from_utf8(value).is_ok_and(|text| crate::check_hash(text).is_ok());
    if [&source.implementation, &source.signature, &source.contract]
        .into_iter()
        .any(|pin| !is_hash(pin))
        || source.links.len() != 128
        || !source.links.chunks_exact(64).all(is_hash)
        || source.canonical_body.is_empty()
        || source.rust.is_empty()
        || source
            .bounded_rust
            .as_ref()
            .is_some_and(|bounded| bounded.is_empty() || *bounded == source.rust)
        || clone.qualified_interface != "stdlib.to_vec"
    {
        return Err(invalid(
            "scoped command requires exact projector metadata and one byte-vector clone",
        ));
    }
    let shared = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        role: BorrowRole::Shared,
    };
    let vector = BodyType::Owner {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    };
    let mut parameters = vec![shared; 5];
    parameters.push(BodyType::boolean());
    let clone_type = PackageCallSignature::byte_vector(clone)?;
    let copy = |data| S::Return {
        value: E::PackageCall {
            reference: clone.clone(),
            signature: clone_type.clone(),
            arguments: vec![literal(data)],
        },
    };
    let wrong = |id, data| comparison(NotEqual, bind(id), literal(data));
    let reject = || copy(&[]);
    let fallback = S::Return {
        value: E::DirectCall {
            reference: source.fallback.clone(),
            signature: DirectCallSignature::borrowed(parameters.clone(), vector.clone())?,
            arguments: (0..6).map(bind).collect(),
        },
    };
    let mut statements = vec![branch(wrong(1, &source.implementation), vec![fallback])];
    if source.bounded_rust.is_none() {
        statements.push(branch(
            E::LogicalNot {
                operand: Box::new(bind(5)),
            },
            vec![reject()],
        ));
    }
    statements.push(local(6, BodyType::Scalar(ScalarType::U8), byte(4)));
    statements.extend(checked_fields_at(
        &source.field,
        6,
        reject(),
        7,
        TEMPORARY_ID_BASE,
    ));
    statements.extend([
        branch(wrong(2, &source.contract), vec![reject()]),
        branch(wrong(3, &source.signature), vec![reject()]),
        branch(wrong(4, &source.links), vec![reject()]),
        branch(
            wrong(15, super::row_projector::SIGNATURE.as_bytes()),
            vec![reject()],
        ),
        branch(wrong(16, &source.canonical_body), vec![reject()]),
    ]);
    if let Some(bounded) = &source.bounded_rust {
        statements.push(branch(bind(5), vec![copy(&source.rust)]));
        statements.push(copy(bounded));
    } else {
        statements.push(copy(&source.rust));
    }
    Ok(ScalarBody {
        callable_kind: Default::default(),
        callable_form: Default::default(),
        parameters,
        result: vector,
        statements,
    })
}
