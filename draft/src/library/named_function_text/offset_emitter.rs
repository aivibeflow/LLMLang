//! Canonical projection of the bootstrap's exact offset emitter.
use crate::canonical_ast::{
    ArgumentRole, BodyType, BorrowRole, CheckedArithmetic, Comparison, DirectCall,
    DirectCallSignature, Expression as E, LoopDirection, LoopMeasure, OwnerBorrow, OwnerKind,
    PackageCall, PackageCallSignature, Place, ScalarBody, ScalarType, Statement as S,
};
use crate::{invalid, Result};

pub(super) const SOURCE: &str = r#"{
    let mut __limit = [0_u8; 4];
    let mut __base = [0_u8; 4];
    let mut __stride = [0_u8; 4];
    let mut __at = call("__scanner", "__scan_contract", __input, 0, b"{");
    let mut __guard = 0_u8;
    while __guard < 2 {
        __at = call("__scanner", "__scan_contract", __input, __at, b"if");
        if __guard == 0 {
            __at = call("__scanner", "__scan_contract", __input, __at, b"index");
            __at = call("__scanner", "__scan_contract", __input, __at, b"<");
            __at = call("__scanner", "__scan_contract", __input, __at, b"0_i32");
        } else {
            __at = call("__decimal", "__scan_contract", __input, __at, &mut __limit[..]);
            __at = call("__scanner", "__scan_contract", __input, __at, b"<");
            __at = call("__scanner", "__scan_contract", __input, __at, b"index");
        }
        __at = call("__scanner", "__scan_contract", __input, __at, b"{");
        __at = call("__scanner", "__scan_contract", __input, __at, b"return");
        __at = call("__scanner", "__scan_contract", __input, __at, b"-");
        __at = call("__scanner", "__scan_contract", __input, __at, b"1_i32");
        __at = call("__scanner", "__scan_contract", __input, __at, b";");
        __at = call("__scanner", "__scan_contract", __input, __at, b"}");
        __guard += 1;
    }
    __at = call("__scanner", "__scan_contract", __input, __at, b"return");
    __at = call("__decimal", "__scan_contract", __input, __at, &mut __base[..]);
    __at = call("__scanner", "__scan_contract", __input, __at, b"+");
    __at = call("__scanner", "__scan_contract", __input, __at, b"index");
    __at = call("__scanner", "__scan_contract", __input, __at, b"*");
    __at = call("__decimal", "__scan_contract", __input, __at, &mut __stride[..]);
    __at = call("__scanner", "__scan_contract", __input, __at, b";");
    __at = call("__scanner", "__scan_contract", __input, __at, b"}");
    __at = call("__scanner", "__scan_contract", __input, __at, b"");
    if __at != slice::len(__input) {
        return stdlib::to_vec(b"");
    }

    let mut __frame = stdlib::to_vec(b"LSX\x01p\x00\x00\x00\x00c\x00\x00\x00\x00");

    stdlib::extend_from_slice(__frame, b"<\x00\x01\x00\x00b\x02\x06\x00\x00");
    stdlib::extend_from_slice(__frame, b"c\xff\xff\xff\xffr\x04\x00\x00\x00");

    stdlib::extend_from_slice(__frame, &[b'c', __limit[0], __limit[1], __limit[2], __limit[3]]);
    stdlib::extend_from_slice(__frame, b"<\x06\x00\x00\x00b\x07\x0b\x00\x00");
    stdlib::extend_from_slice(__frame, b"c\xff\xff\xff\xffr\x09\x00\x00\x00");

    stdlib::extend_from_slice(__frame, &[b'c', __base[0], __base[1], __base[2], __base[3]]);
    stdlib::extend_from_slice(__frame, &[b'c', __stride[0], __stride[1], __stride[2], __stride[3]]);
    stdlib::extend_from_slice(__frame, b"*\x00\x0c\x00\x00+\x0b\x0d\x00\x00");
    __frame
}"#;

pub const SIGNATURE: &str = "(input: ByteSlice) -> ByteVec";

pub(super) fn body(
    scanner: &DirectCall,
    decimal: &DirectCall,
    clone: &PackageCall,
    append: &PackageCall,
) -> Result<ScalarBody> {
    use ScalarType::{Usize, U8};
    if clone.qualified_interface != "stdlib.to_vec"
        || append.qualified_interface != "stdlib.extend_from_slice"
    {
        return Err(invalid(
            "offset emitter requires its exact vector operations in source order",
        ));
    }
    let clone_signature = PackageCallSignature::byte_vector(clone)?;
    let append_signature = PackageCallSignature::byte_vector(append)?;
    let byte = Box::new(BodyType::Scalar(U8));
    let shared = BodyType::Sequence {
        element: byte.clone(),
        role: BorrowRole::Shared,
    };
    let exclusive = BodyType::Sequence {
        element: byte.clone(),
        role: BorrowRole::Exclusive,
    };
    let array = BodyType::Array {
        element: byte.clone(),
        length: 4,
    };
    let vector = BodyType::Owner {
        element: byte,
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    };
    let size = BodyType::Scalar(Usize);
    let binding = |id| E::Binding { id };
    let integer = |ty, value: u8| E::Integer {
        ty,
        value: value.to_string(),
    };
    let bytes = |bytes: &[u8]| E::ByteString {
        bytes: bytes.to_vec(),
        length: bytes.len() as u64,
    };
    let compare = |operator, left, right| E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    };
    let assign = |id, value| S::Assign {
        place: Place::Local { id },
        value,
    };
    let token = |start, value: &[u8]| E::DirectCall {
        reference: scanner.clone(),
        signature: DirectCallSignature::Borrowed {
            parameters: vec![shared.clone(), size.clone(), shared.clone()],
            argument_roles: vec![
                ArgumentRole::Shared,
                ArgumentRole::Value,
                ArgumentRole::Shared,
            ],
            result: size.clone(),
        },
        arguments: vec![binding(0), start, bytes(value)],
    };
    let advance = |value: &[u8]| assign(4, token(binding(4), value));
    let number = |id| {
        assign(
            4,
            E::DirectCall {
                reference: decimal.clone(),
                signature: DirectCallSignature::Borrowed {
                    parameters: vec![shared.clone(), size.clone(), exclusive.clone()],
                    argument_roles: vec![
                        ArgumentRole::Shared,
                        ArgumentRole::Value,
                        ArgumentRole::Exclusive,
                    ],
                    result: size.clone(),
                },
                arguments: vec![binding(0), binding(4), binding(id)],
            },
        )
    };
    let clone_bytes = |value: &[u8]| E::PackageCall {
        reference: clone.clone(),
        signature: clone_signature.clone(),
        arguments: vec![bytes(value)],
    };
    let append_bytes = |value| S::Discard {
        value: E::PackageCall {
            reference: append.clone(),
            signature: append_signature.clone(),
            arguments: vec![binding(6), value],
        },
    };
    let frame_word = |id| E::ArrayLiteral {
        length: 5,
        elements: std::iter::once(integer(U8, b'c'))
            .chain((0..4).map(|index| E::Index {
                base: Box::new(binding(id)),
                index: Box::new(integer(Usize, index)),
            }))
            .collect(),
    };
    let mut statements: Vec<_> = (1..=3)
        .map(|id| S::Let {
            id,
            ty: array.clone(),
            initializer: E::ArrayLiteral {
                length: 4,
                elements: vec![integer(U8, 0); 4],
            },
        })
        .collect();
    statements.extend([
        S::Let {
            id: 4,
            ty: size.clone(),
            initializer: token(integer(Usize, 0), b"{"),
        },
        S::Let {
            id: 5,
            ty: BodyType::Scalar(U8),
            initializer: integer(U8, 0),
        },
        S::While {
            condition: compare(Comparison::Less, binding(5), integer(U8, 2)),
            measure: LoopMeasure {
                counter: 5,
                bound: integer(U8, 2),
                direction: LoopDirection::IncrementToBound,
            },
            body: vec![
                advance(b"if"),
                S::If {
                    condition: compare(Comparison::Equal, binding(5), integer(U8, 0)),
                    then_branch: vec![advance(b"index"), advance(b"<"), advance(b"0_i32")],
                    else_branch: vec![number(1), advance(b"<"), advance(b"index")],
                },
                advance(b"{"),
                advance(b"return"),
                advance(b"-"),
                advance(b"1_i32"),
                advance(b";"),
                advance(b"}"),
                assign(
                    5,
                    E::CheckedArithmetic {
                        operator: CheckedArithmetic::Add,
                        left: Box::new(binding(5)),
                        right: Box::new(integer(U8, 1)),
                    },
                ),
            ],
        },
        advance(b"return"),
        number(2),
        advance(b"+"),
        advance(b"index"),
        advance(b"*"),
        number(3),
        advance(b";"),
        advance(b"}"),
        advance(b""),
        S::If {
            condition: compare(
                Comparison::NotEqual,
                binding(4),
                E::SliceLen {
                    operand: Box::new(binding(0)),
                },
            ),
            then_branch: vec![S::Return {
                value: clone_bytes(b""),
            }],
            else_branch: Vec::new(),
        },
        S::Let {
            id: 6,
            ty: vector.clone(),
            initializer: clone_bytes(b"LSX\x01p\x00\x00\x00\x00c\x00\x00\x00\x00"),
        },
        append_bytes(bytes(b"<\x00\x01\x00\x00b\x02\x06\x00\x00")),
        append_bytes(bytes(b"c\xff\xff\xff\xffr\x04\x00\x00\x00")),
        append_bytes(frame_word(1)),
        append_bytes(bytes(b"<\x06\x00\x00\x00b\x07\x0b\x00\x00")),
        append_bytes(bytes(b"c\xff\xff\xff\xffr\x09\x00\x00\x00")),
        append_bytes(frame_word(2)),
        append_bytes(frame_word(3)),
        append_bytes(bytes(b"*\x00\x0c\x00\x00+\x0b\x0d\x00\x00")),
        S::Return { value: binding(6) },
    ]);
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![shared],
        result: vector,
        statements,
    })
}
