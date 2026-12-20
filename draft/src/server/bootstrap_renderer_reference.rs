//! Independent typed reference for the archived scalar frame renderer.
use super::{validation, Result};
use llmlang_spg::canonical_ast::{
    AuthoredExpression as E, AuthoredPlace, AuthoredStatement as S, BodyType, BorrowRole,
    CheckedArithmetic as Arith, Comparison as Cmp, ConversionMode, OwnerBorrow, OwnerKind,
    PackageCall, PackageCallSignature, ScalarBody, ScalarCallableKind, ScalarType,
    ScalarType::{Bool, Usize, U8},
};

mod dispatch;
mod expressions;

/// Exact resolved vector operations shared by the independent body sections.
struct Ops {
    clone: PackageCall,
    append: PackageCall,
    clone_signature: PackageCallSignature,
    append_signature: PackageCallSignature,
}

impl Ops {
    fn clone(&self, source: E) -> E {
        E::PackageCall {
            reference: self.clone.clone(),
            signature: self.clone_signature.clone(),
            arguments: vec![source],
        }
    }

    fn append(&self, source: E) -> S {
        S::Discard(E::PackageCall {
            reference: self.append.clone(),
            signature: self.append_signature.clone(),
            arguments: vec![var("output"), source],
        })
    }

    fn text(&self, bytes: &[u8]) -> S {
        self.append(lit(bytes))
    }
}

fn var(name: &str) -> E {
    E::Name(name.into())
}

fn num(ty: ScalarType, value: u64) -> E {
    E::Integer {
        ty,
        value: value.to_string(),
    }
}

fn byte(value: u8) -> E {
    num(U8, value.into())
}

fn size(value: u64) -> E {
    num(Usize, value)
}

fn lit(bytes: &[u8]) -> E {
    E::ByteString(bytes.to_vec())
}

fn at(base: E, index: E) -> E {
    E::Index {
        base: Box::new(base),
        index: Box::new(index),
    }
}

fn bin(operator: Arith, left: E, right: E) -> E {
    E::CheckedArithmetic {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn cmp(operator: Cmp, left: E, right: E) -> E {
    E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn eq(name: &str, value: u8) -> E {
    cmp(Cmp::Equal, var(name), byte(value))
}

fn let_(name: &str, ty: BodyType, initializer: E) -> S {
    S::Let {
        name: name.into(),
        ty,
        initializer,
    }
}

fn set(name: &str, value: E) -> S {
    S::Assign {
        place: AuthoredPlace::Local(name.into()),
        compound: None,
        value,
    }
}

fn branch(condition: E, then_branch: Vec<S>, else_branch: Vec<S>) -> S {
    S::If {
        condition,
        then_branch,
        else_branch,
    }
}

fn choose(ty: BodyType, condition: E, then_value: E, else_value: E) -> E {
    E::ValueIf {
        ty,
        condition: Box::new(condition),
        then_statements: vec![],
        then_value: Box::new(then_value),
        else_statements: vec![],
        else_value: Box::new(else_value),
    }
}

fn bits(length: u64) -> BodyType {
    BodyType::Array {
        element: Box::new(scalar(U8)),
        length,
    }
}

fn scalar(ty: ScalarType) -> BodyType {
    BodyType::Scalar(ty)
}

fn shared() -> BodyType {
    BodyType::Sequence {
        role: BorrowRole::Shared,
        element: Box::new(scalar(U8)),
    }
}

fn arr(elements: Vec<E>) -> E {
    E::ArrayLiteral { elements }
}

fn full(name: &str, length: u64) -> E {
    E::RangeSlice {
        base: Box::new(var(name)),
        start: Box::new(size(0)),
        end: Some(Box::new(size(length))),
    }
}

fn widen(operand: E) -> E {
    E::IntegerConversion {
        source: U8,
        target: Usize,
        mode: ConversionMode::Proof,
        operand: Box::new(operand),
    }
}

/// A fixed renderer variable name is the prefix byte and both hex digits.
fn variable(index: &str, needs_widening: bool) -> E {
    let digit = |operator| {
        let radix = if needs_widening { byte(16) } else { size(16) };
        let digit = bin(operator, var(index), radix);
        at(
            var("hex"),
            if needs_widening { widen(digit) } else { digit },
        )
    };
    arr(vec![
        byte(b'v'),
        digit(Arith::Divide),
        digit(Arith::Remainder),
    ])
}

/// Reconstruct the selected header, keeping the arity read inside the non-read path.
fn header() -> E {
    let arity_choice = |forms: [&[u8]; 3]| {
        choose(
            shared(),
            eq("arity", 0),
            lit(forms[0]),
            choose(shared(), eq("arity", 1), lit(forms[1]), lit(forms[2])),
        )
    };
    E::ValueIf {
        ty: shared(),
        condition: Box::new(var("reads")),
        then_statements: vec![],
        then_value: Box::new(lit(b"pub fn scalar(p0: &[u8], p1: i32) -> Option<i32> {\n")),
        else_statements: vec![
            let_("helper_mode", scalar(Bool), var("helper")),
            let_("arity", scalar(U8), at(var("input"), size(3))),
        ],
        else_value: Box::new(choose(
            shared(),
            var("helper_mode"),
            arity_choice([
                b"fn helper() -> Option<i32> {\n",
                b"fn helper(p0: i32) -> Option<i32> {\n",
                b"fn helper(p0: i32, p1: i32) -> Option<i32> {\n",
            ]),
            arity_choice([
                b"pub fn scalar() -> Option<i32> {\n",
                b"pub fn scalar(p0: i32) -> Option<i32> {\n",
                b"pub fn scalar(p0: i32, p1: i32) -> Option<i32> {\n",
            ]),
        )),
    }
}

/// Build the complete reference body independently of the callable-source reader.
pub(super) fn body(clone: PackageCall, append: PackageCall) -> Result<ScalarBody> {
    let ops = Ops {
        clone_signature: PackageCallSignature::byte_vector(&clone).map_err(validation)?,
        append_signature: PackageCallSignature::byte_vector(&append).map_err(validation)?,
        clone,
        append,
    };
    let vector = BodyType::Owner {
        element: Box::new(scalar(U8)),
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    };
    let offset_at = |delta| at(var("input"), bin(Arith::Add, var("offset"), size(delta)));
    let statements = vec![
        let_("hex", shared(), lit(b"0123456789abcdef")),
        let_(
            "reads",
            scalar(Bool),
            cmp(Cmp::Equal, at(var("input"), size(2)), byte(b'R')),
        ),
        let_("header", shared(), header()),
        let_("output", vector.clone(), ops.clone(var("header"))),
        let_(
            "length",
            scalar(Usize),
            E::SliceLen {
                operand: Box::new(var("input")),
            },
        ),
        let_("offset", scalar(Usize), size(4)),
        let_("index", scalar(Usize), size(0)),
        let_("in_block", scalar(Bool), E::Bool(false)),
        S::While {
            condition: cmp(Cmp::Less, var("offset"), var("length")),
            body: vec![
                let_("opcode", scalar(U8), at(var("input"), var("offset"))),
                let_("first", scalar(U8), offset_at(1)),
                let_("second", scalar(U8), offset_at(2)),
                let_("left", bits(3), variable("first", true)),
                let_("right", bits(3), variable("second", true)),
                dispatch::dispatch(&ops),
                set("offset", bin(Arith::Add, var("offset"), size(5))),
                set("index", bin(Arith::Add, var("index"), size(1))),
            ],
        },
        let_(
            "last",
            scalar(Usize),
            bin(Arith::Subtract, var("index"), size(1)),
        ),
        ops.text(b"    Some("),
        let_("last_name", bits(3), variable("last", false)),
        ops.append(full("last_name", 3)),
        ops.text(b")\n}\n"),
        S::Return(var("output")),
    ];
    ScalarBody::normalize_with_comparison_strides(
        &[
            ("input".into(), shared()),
            ("helper".into(), scalar(Bool)),
            ("callee_arity".into(), scalar(U8)),
        ],
        vector,
        &statements,
        ScalarCallableKind::Synchronous,
    )
    .map_err(validation)
}
