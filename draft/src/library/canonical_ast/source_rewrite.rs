//! Typed constructors for byte framing.
use super::{BodyType, CheckedArithmetic, Comparison, Expression as E, Place, ScalarType, Statement as S};

pub(super) fn local(id: u32, ty: BodyType, initializer: E) -> S {
    S::Let {
        id,
        ty,
        initializer,
    }
}
pub(super) fn bind(id: u32) -> E {
    E::Binding { id }
}
pub(super) fn literal(value: &[u8]) -> E {
    E::ByteString {
        length: value.len() as u64,
        bytes: value.to_vec(),
    }
}
pub(super) fn integer(value: u64) -> E {
    E::Integer {
        ty: ScalarType::Usize,
        value: value.to_string(),
    }
}
pub(super) fn byte(value: u8) -> E {
    E::Integer {
        ty: ScalarType::U8,
        value: value.to_string(),
    }
}
pub(super) fn assign(id: u32, value: E) -> S {
    S::Assign {
        place: Place::Local { id },
        value,
    }
}
pub(super) fn comparison(operator: Comparison, left: E, right: E) -> E {
    E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}
fn arithmetic(operator: CheckedArithmetic, left: E, right: E) -> E {
    E::CheckedArithmetic {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}
pub(super) fn add(left: E, right: E) -> E {
    arithmetic(CheckedArithmetic::Add, left, right)
}
pub(super) fn window(base: E, start: E, end: Option<E>) -> E {
    E::RangeSlice {
        base: Box::new(base),
        start: Box::new(start),
        end: end.map(Box::new),
    }
}
pub(super) fn index(id: u32, slot: u32) -> E {
    E::Index {
        base: Box::new(bind(id)),
        index: Box::new(bind(slot)),
    }
}
pub(super) fn length(id: u32) -> E {
    E::SliceLen {
        operand: Box::new(bind(id)),
    }
}
pub(super) fn branch(condition: E, then_branch: Vec<S>) -> S {
    S::If {
        condition,
        then_branch,
        else_branch: Vec::new(),
    }
}
