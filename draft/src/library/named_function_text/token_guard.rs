//! Canonical projection of the counted, four-byte bootstrap operand guard.
use crate::canonical_ast::{
    ArgumentRole, BodyType, BorrowRole, CheckedArithmetic, Comparison, DirectCall,
    DirectCallSignature, Expression as E, LoopDirection, LoopMeasure, Place, ScalarBody,
    ScalarType, Statement as S, TEMPORARY_ID_BASE,
};

pub(super) const SOURCE: &str = r#"{
    let __length = slice::len(__input);
    if slice::len(__result) != 4 {
        return false;
    }
    let mut __at = call("__scanner", "__scan_contract", __input, 0, b"{");
    __at = call("__scanner", "__scan_contract", __input, __at, b"if");
    let mut __slot: USize = 0;
    while __slot < 2 {
        let __on_length = call("__scanner", "__scan_contract", __input, __at, b"length");
        if __on_length <= __length {
            __result[__slot] = 0;
            __at = __on_length;
        } else {
            __result[__slot] = 1;
            __at = call("__scanner", "__scan_contract", __input, __at, b"capacity");
        }
        let __delimiter = if __slot == 0 { &b"<"[..] } else { &b"{"[..] };
        __at = call("__scanner", "__scan_contract", __input, __at, __delimiter);
        __slot += 1;
    }
    while __slot < 4 {
        __at = call("__scanner", "__scan_contract", __input, __at, b"return");
        let __on_zero = call("__scanner", "__scan_contract", __input, __at, b"0_i32");
        if __on_zero <= __length {
            __result[__slot] = 0;
            __at = __on_zero;
        } else {
            __result[__slot] = 1;
            __at = call("__scanner", "__scan_contract", __input, __at, b"1_i32");
        }
        __at = call("__scanner", "__scan_contract", __input, __at, b";");
        __at = call("__scanner", "__scan_contract", __input, __at, b"}");
        __slot += 1;
    }
    call("__scanner", "__scan_contract", __input, __at, b"") == __length
}"#;

pub fn body(reference: DirectCall) -> ScalarBody {
    use Comparison::{Equal, Less, LessOrEqual, NotEqual};
    use ScalarType::{Bool, Usize, U8};
    let shared = BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared };
    let exclusive = BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Exclusive };
    let size = BodyType::Scalar(Usize);
    let binding = |id| E::Binding { id };
    let literal = |bytes: &[u8]| E::ByteString { bytes: bytes.to_vec(), length: bytes.len() as u64 };
    let integer = |ty, value: u8| E::Integer { ty, value: value.to_string() };
    let word = |value| integer(Usize, value);
    let len = |id| E::SliceLen { operand: Box::new(binding(id)) };
    let compare = |operator, left, right| E::Compare { operator, left: Box::new(left), right: Box::new(right) };
    let local = |id, initializer| S::Let { id, ty: size.clone(), initializer };
    let assign = |id, value| S::Assign { place: Place::Local { id }, value };
    let scan = |start, token| E::DirectCall {
        reference: reference.clone(),
        signature: DirectCallSignature::Borrowed {
            parameters: vec![shared.clone(), size.clone(), shared.clone()],
            argument_roles: vec![ArgumentRole::Shared, ArgumentRole::Value, ArgumentRole::Shared],
            result: size.clone(),
        },
        arguments: vec![binding(0), start, token],
    };
    let advance = |bytes: &[u8]| assign(3, scan(binding(3), literal(bytes)));
    let choose = |id, first: &[u8], second: &[u8]| {
        let write = |value| S::Assign {
            place: Place::Element { base: Box::new(binding(1)), index: Box::new(binding(4)) },
            value: integer(U8, value),
        };
        [
            local(id, scan(binding(3), literal(first))),
            S::If {
                condition: compare(LessOrEqual, binding(id), binding(2)),
                then_branch: vec![write(0), assign(3, binding(id))],
                else_branch: vec![write(1), advance(second)],
            },
        ]
    };
    let joined = |bytes: &[u8]| vec![S::TempLet {
        id: TEMPORARY_ID_BASE, ty: shared.clone(), initializer: literal(bytes),
    }];
    let counted = |end, mut body: Vec<S>| {
        body.push(assign(4, E::CheckedArithmetic {
            operator: CheckedArithmetic::Add, left: Box::new(binding(4)), right: Box::new(word(1)),
        }));
        S::While {
            condition: compare(Less, binding(4), word(end)), body,
            measure: LoopMeasure { counter: 4, bound: word(end), direction: LoopDirection::IncrementToBound },
        }
    };
    ScalarBody {
        callable_form: Default::default(), callable_kind: Default::default(),
        parameters: vec![shared.clone(), exclusive], result: BodyType::Scalar(Bool),
        statements: vec![
            local(2, len(0)),
            S::If {
                condition: compare(NotEqual, len(1), word(4)),
                then_branch: vec![S::Return { value: E::Bool { value: false } }],
                else_branch: Vec::new(),
            },
            local(3, scan(word(0), literal(b"{"))),
            advance(b"if"),
            local(4, word(0)),
            counted(2, [
                choose(5, b"length", b"capacity").to_vec(),
                vec![
                    S::If {
                        condition: compare(Equal, binding(4), word(0)),
                        then_branch: joined(b"<"), else_branch: joined(b"{"),
                    },
                    S::Let { id: 6, ty: shared.clone(), initializer: binding(TEMPORARY_ID_BASE) },
                    assign(3, scan(binding(3), binding(6))),
                ],
            ].concat()),
            counted(4, [
                vec![advance(b"return")],
                choose(7, b"0_i32", b"1_i32").to_vec(),
                vec![advance(b";"), advance(b"}")],
            ].concat()),
            S::Return { value: compare(Equal, scan(binding(3), literal(b"")), binding(2)) },
        ],
    }
}
