//! Typed projection of the two exact consumers of the checked field scanner.
use super::{
    row_projector::checked_fields_at,
    source_rewrite::{assign, bind, branch, byte, comparison, literal, local},
    BodyType, BorrowRole, Comparison, DirectCall, DirectCallSignature, Expression as E,
    OwnerBorrow, OwnerKind, PackageCall, PackageCallSignature, ScalarBody, ScalarType,
    Statement as S, TEMPORARY_ID_BASE,
};
use crate::{invalid, Result};

pub const SIGNATURE: &str = "(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice, full: Bool) -> ByteVec";

pub(crate) struct Routes {
    pub(crate) keys: Vec<String>,
    pub(crate) signatures: Vec<(String, String)>,
}

/// Encode the command consumer with the exact link literal from its named source.
pub(crate) fn project(
    calls: &[DirectCall],
    clone: &PackageCall,
    links: Option<&[u8]>,
    routes: Routes,
) -> Result<ScalarBody> {
    use Comparison::{Equal, NotEqual};
    let shared = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        role: BorrowRole::Shared,
    };
    let byte_type = BodyType::Scalar(ScalarType::U8);
    let vector = BodyType::Owner {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    };
    if crate::canonical_ast::ByteVectorOperation::resolve(clone).ok()
        != Some(crate::canonical_ast::ByteVectorOperation::Clone)
        || !(2..=3).contains(&calls.len())
    {
        return Err(invalid("expected exact command dispatcher references"));
    }
    if routes.keys.len() != 20 || routes.signatures.len() != if calls.len() == 2 { 20 } else { 0 } {
        return Err(invalid("incomplete dispatcher comparisons"));
    }
    let clone_signature = PackageCallSignature::byte_vector(clone)?;
    let reject = S::Return {
        value: E::PackageCall {
            reference: clone.clone(),
            signature: clone_signature,
            arguments: vec![literal(b"")],
        },
    };
    let call = |slot: usize, arguments: &[u32], tail_bool: bool| -> Result<S> {
        let mut parameters = vec![shared.clone(); arguments.len()];
        if tail_bool {
            *parameters.last_mut().unwrap() = BodyType::boolean();
        }
        Ok(S::Return {
            value: E::DirectCall {
                reference: calls[slot].clone(),
                signature: DirectCallSignature::borrowed(parameters, vector.clone())?,
                arguments: arguments.iter().copied().map(bind).collect(),
            },
        })
    };
    let eq = |value: &[u8]| comparison(Equal, bind(1), literal(value));
    let wrong = |field, value: &[u8]| comparison(NotEqual, bind(field), literal(value));
    let mut statements = Vec::new();
    let mut parameters = vec![shared.clone(); 5];
    if calls.len() == 3 {
        if links.is_some() {
            return Err(invalid(
                "combined command dispatcher delegates its link checks",
            ));
        }
        parameters.push(BodyType::boolean());
        let mut full = Vec::new();
        // The first group tests full once, then checks ten keys in order.
        for pin in &routes.keys[..10] {
            full.push(branch(
                eq(pin.as_bytes()),
                vec![call(0, &[0, 1, 2, 3, 4], false)?],
            ));
        }
        statements.push(branch(bind(5), full));
        for pin in &routes.keys[10..] {
            statements.push(branch(
                eq(pin.as_bytes()),
                vec![call(0, &[0, 1, 2, 3, 4], false)?],
            ));
        }
        statements.push(local(6, byte_type, byte(3)));
        statements.extend(checked_fields_at(
            &calls[1],
            6,
            reject,
            7,
            TEMPORARY_ID_BASE,
        ));
        statements.push(call(2, &[16, 15, 1, 3, 4, 5], true)?);
    } else {
        let expected_links = links
            .filter(|bytes| {
                bytes.len() == 128
                    && bytes.chunks_exact(64).all(|pin| {
                        std::str::from_utf8(pin).is_ok_and(|text| crate::check_hash(text).is_ok())
                    })
            })
            .ok_or_else(|| invalid("command dispatcher requires two exact link identities"))?;
        statements.push(local(5, byte_type, byte(3)));
        statements.push(branch(
            eq(routes.keys[0].as_bytes()),
            vec![assign(5, byte(4))],
        ));
        statements.extend(checked_fields_at(
            &calls[0],
            5,
            reject.clone(),
            6,
            TEMPORARY_ID_BASE,
        ));
        for (key, (prototype, signature)) in routes.keys.iter().zip(&routes.signatures) {
            statements.push(branch(
                eq(key.as_bytes()),
                vec![
                    branch(wrong(14, prototype.as_bytes()), vec![reject.clone()]),
                    branch(wrong(3, signature.as_bytes()), vec![reject.clone()]),
                    branch(
                        wrong(2, crate::named_function_text::empty_function_contract().as_bytes()),
                        vec![reject.clone()],
                    ),
                    branch(wrong(4, expected_links), vec![reject.clone()]),
                    call(1, &[15], false)?,
                ],
            ));
        }
        statements.push(reject);
    }
    Ok(ScalarBody {
        callable_kind: Default::default(),
        callable_form: Default::default(),
        parameters,
        result: vector,
        statements,
    })
}
