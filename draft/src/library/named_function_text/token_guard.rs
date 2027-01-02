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

pub(super) const STORED_SOURCE: &str = r#"{
    let __length = slice::len(__input);
    if slice::len(__result) != 4 {
        return false;
    }
    let mut __at = call("__scanner", "__scan_contract", __input, 0, b"{");
    __at = call("__scanner", "__scan_contract", __input, __at, b"if");
    let __open = call("__scanner", "__scan_contract", __input, __at, b"(");
    if __open <= __length {
        __at = __open;
    }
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
        if __slot == 1 {
            if __open <= __length {
                __at = call("__scanner", "__scan_contract", __input, __at, b")");
            }
        }
        let __delimiter = if __slot == 0 { &b"<"[..] } else { &b"{"[..] };
        __at = call("__scanner", "__scan_contract", __input, __at, __delimiter);
        __slot += 1;
    }
    while __slot < 4 {
        __at = call("__scanner", "__scan_contract", __input, __at, b"return");
        if __open <= __length {
            let __stored_zero = call("__scanner", "__scan_contract", __input, __at, b"0i32");
            if __stored_zero <= __length {
                __result[__slot] = 0;
                __at = __stored_zero;
            } else {
                __result[__slot] = 1;
                __at = call("__scanner", "__scan_contract", __input, __at, b"1i32");
            }
        } else {
            let __on_zero = call("__scanner", "__scan_contract", __input, __at, b"0_i32");
            if __on_zero <= __length {
                __result[__slot] = 0;
                __at = __on_zero;
            } else {
                __result[__slot] = 1;
                __at = call("__scanner", "__scan_contract", __input, __at, b"1_i32");
            }
        }
        __at = call("__scanner", "__scan_contract", __input, __at, b";");
        __at = call("__scanner", "__scan_contract", __input, __at, b"}");
        __slot += 1;
    }
    call("__scanner", "__scan_contract", __input, __at, b"") == __length
}"#;

/// Derive the exact member-local providers for the two source borrow
/// checks. Rebind the nested scanner before projecting the exclusive writer.
pub(crate) fn source_borrow_pins(member: &str) -> crate::Result<[String; 2]> {
    use super::{member_pin, Form};
    use crate::canonical_ast::empty_length_contract as EMPTY;

    let field = member_pin(
        member, "(input: ByteSlice, start: USize) -> USize", Form::FieldEnd,
        &[], super::field_end_body(),
    )?;
    let scanner = member_pin(
        member, "(input: ByteSlice, start: USize, token: ByteSlice) -> USize", Form::TokenScan,
        &[], super::token_scan_body(),
    )?;
    let edge = DirectCall { impl_hash: scanner, required_contract_hash: EMPTY().into() };
    let writer = member_pin(
        member, r#"(input: ByteSlice, result: "&mut [U8]") -> Bool"#, Form::StoredTokenGuard,
        &[("__scanner", &edge.impl_hash), ("__scan_contract", EMPTY())], body(edge.clone(), true),
    )?;
    Ok([field, writer])
}

pub fn body(reference: DirectCall, stored: bool) -> ScalarBody {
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
    let slot = if stored { 5 } else { 4 };
    let parenthesized = || compare(LessOrEqual, binding(4), binding(2));
    let choose = |id, first: &[u8], second: &[u8]| {
        let write = |value| S::Assign {
            place: Place::Element { base: Box::new(binding(1)), index: Box::new(binding(slot)) },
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
        body.push(assign(slot, E::CheckedArithmetic {
            operator: CheckedArithmetic::Add, left: Box::new(binding(slot)), right: Box::new(word(1)),
        }));
        S::While {
            condition: compare(Less, binding(slot), word(end)), body,
            measure: LoopMeasure { counter: slot, bound: word(end), direction: LoopDirection::IncrementToBound },
        }
    };
    let mut statements = vec![
        local(2, len(0)),
        S::If {
            condition: compare(NotEqual, len(1), word(4)),
            then_branch: vec![S::Return { value: E::Bool { value: false } }],
            else_branch: Vec::new(),
        },
        local(3, scan(word(0), literal(b"{"))),
        advance(b"if"),
    ];
    if stored {
        statements.push(local(4, scan(binding(3), literal(b"("))));
        statements.push(S::If {
            condition: parenthesized(),
            then_branch: vec![assign(3, binding(4))],
            else_branch: vec![],
        });
    }
    statements.push(local(slot, word(0)));
    let mut names = choose(slot + 1, b"length", b"capacity").to_vec();
    if stored {
        names.push(S::If {
            condition: compare(Equal, binding(slot), word(1)),
            then_branch: vec![S::If {
                condition: parenthesized(),
                then_branch: vec![advance(b")")],
                else_branch: vec![],
            }],
            else_branch: vec![],
        });
    }
    names.extend([
        S::If {
            condition: compare(Equal, binding(slot), word(0)),
            then_branch: joined(b"<"), else_branch: joined(b"{"),
        },
        S::Let { id: slot + 2, ty: shared.clone(), initializer: binding(TEMPORARY_ID_BASE) },
        assign(3, scan(binding(3), binding(slot + 2))),
    ]);
    statements.push(counted(2, names));
    let mut returns = vec![advance(b"return")];
    if stored {
        returns.push(S::If {
            condition: parenthesized(),
            then_branch: choose(8, b"0i32", b"1i32").to_vec(),
            else_branch: choose(9, b"0_i32", b"1_i32").to_vec(),
        });
    } else {
        returns.extend(choose(7, b"0_i32", b"1_i32"));
    }
    returns.extend([advance(b";"), advance(b"}")]);
    statements.push(counted(4, returns));
    statements.push(S::Return { value: compare(Equal, scan(binding(3), literal(b"")), binding(2)) });
    ScalarBody {
        callable_form: Default::default(), callable_kind: Default::default(),
        parameters: vec![shared, exclusive], result: BodyType::Scalar(Bool), statements,
    }
}
