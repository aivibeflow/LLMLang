//! Named bootstrap projection for cloning one of two static byte views.
use crate::{
    canonical_ast::{
        BodyType, BorrowRole, Expression, OwnerBorrow, OwnerKind, PackageCall,
        PackageCallSignature, ScalarBody, ScalarType, Statement, TEMPORARY_ID_BASE,
    },
    invalid, Result,
};

pub(super) const SOURCE: &str = r#"{
    let __selected = if __condition { &b"__true_bytes"[..] } else { &b"__false_bytes"[..] };
    stdlib::to_vec(__selected)
}"#;

pub(super) fn project(clone: &PackageCall, [when_true, when_false]: [Vec<u8>; 2]) -> Result<ScalarBody> {
    if clone.package_slot != "stdlib" || clone.qualified_interface != "stdlib.to_vec" {
        return Err(invalid("literal choice requires the exact stdlib.to_vec requirement"));
    }
    let byte = Box::new(BodyType::Scalar(ScalarType::U8));
    let shared = BodyType::Sequence { element: byte.clone(), role: BorrowRole::Shared };
    let branch = |bytes: Vec<u8>| vec![Statement::TempLet {
        id: TEMPORARY_ID_BASE,
        ty: shared.clone(),
        initializer: Expression::ByteString { length: bytes.len() as u64, bytes },
    }];
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![BodyType::Scalar(ScalarType::Bool)],
        result: BodyType::Owner { element: byte, kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned },
        statements: vec![
            Statement::If {
                condition: Expression::Binding { id: 0 },
                then_branch: branch(when_true),
                else_branch: branch(when_false),
            },
            Statement::Let {
                id: 1,
                ty: shared,
                initializer: Expression::Binding { id: TEMPORARY_ID_BASE },
            },
            Statement::Return {
                value: Expression::PackageCall {
                    reference: clone.clone(),
                    signature: PackageCallSignature::byte_vector(clone)?,
                    arguments: vec![Expression::Binding { id: 1 }],
                },
            },
        ],
    })
}
