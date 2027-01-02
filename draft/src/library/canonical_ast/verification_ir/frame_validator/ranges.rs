//! Checked interval operations used by the validator's source verifier.

use crate::{
    canonical_ast::{CheckedArithmetic, Comparison, ScalarType},
    invalid, Result,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Range {
    pub(super) ty: ScalarType,
    pub(super) lo: i128,
    pub(super) hi: i128,
}

impl Range {
    pub(super) fn domain(ty: ScalarType) -> Result<Self> {
        use ScalarType::*;
        let (lo, hi) = match ty {
            Bool => (0, 1),
            U8 => (0, u8::MAX.into()),
            I32 => (i32::MIN.into(), i32::MAX.into()),
            Usize => (0, u64::MAX.into()),
            _ => return Err(invalid("unsupported validator verification scalar type")),
        };
        Ok(Self { ty, lo, hi })
    }

    pub(super) fn checked(ty: ScalarType, lo: i128, hi: i128) -> Result<Self> {
        let domain = Self::domain(ty)?;
        if lo < domain.lo || hi > domain.hi || lo > hi {
            return Err(invalid("validator range exceeds its typed domain"));
        }
        Ok(Self { ty, lo, hi })
    }

    pub(super) fn constant(ty: ScalarType, value: impl Into<i128>) -> Result<Self> {
        let value = value.into();
        Self::checked(ty, value, value)
    }

    pub(super) fn point(self) -> Result<i128> {
        if self.lo != self.hi {
            return Err(invalid("validator relation requires a singleton operand"));
        }
        Ok(self.lo)
    }

    pub(super) fn join(self, other: Self) -> Result<Self> {
        self.same_type(other)?;
        Self::checked(self.ty, self.lo.min(other.lo), self.hi.max(other.hi))
    }

    pub(super) fn truth(self) -> Result<(bool, bool)> {
        if self.ty != ScalarType::Bool {
            return Err(invalid("validator branch requires a Boolean condition"));
        }
        Ok((self.hi == 1, self.lo == 0))
    }

    fn same_type(self, other: Self) -> Result<()> {
        if self.ty != other.ty {
            return Err(invalid("validator operation has mixed scalar types"));
        }
        Ok(())
    }

    pub(super) fn arithmetic(self, op: CheckedArithmetic, rhs: Self) -> Result<Self> {
        self.same_type(rhs)?;
        let overflow = || invalid("validator arithmetic exceeds the interval checker");
        let (lo, hi) = match op {
            CheckedArithmetic::Add => (self.lo.checked_add(rhs.lo), self.hi.checked_add(rhs.hi)),
            CheckedArithmetic::Subtract => {
                (self.lo.checked_sub(rhs.hi), self.hi.checked_sub(rhs.lo))
            }
            CheckedArithmetic::Multiply if self.lo >= 0 && rhs.lo >= 0 => {
                (self.lo.checked_mul(rhs.lo), self.hi.checked_mul(rhs.hi))
            }
            CheckedArithmetic::Divide if self.lo >= 0 && rhs.lo > 0 => {
                (self.lo.checked_div(rhs.hi), self.hi.checked_div(rhs.lo))
            }
            _ => {
                return Err(invalid(
                    "validator arithmetic has unsupported operand bounds",
                ))
            }
        };
        Self::checked(self.ty, lo.ok_or_else(overflow)?, hi.ok_or_else(overflow)?)
    }

    pub(super) fn compare(self, op: Comparison, rhs: Self) -> Result<Self> {
        self.same_type(rhs)?;
        let disjoint = self.hi < rhs.lo || rhs.hi < self.lo;
        let equal = self.lo == self.hi && self == rhs;
        let (must, may) = match op {
            Comparison::Equal => (equal, !disjoint),
            Comparison::NotEqual => (disjoint, !equal),
            Comparison::Less => (self.hi < rhs.lo, self.lo < rhs.hi),
            Comparison::LessOrEqual => (self.hi <= rhs.lo, self.lo <= rhs.hi),
            Comparison::Greater => (self.lo > rhs.hi, self.hi > rhs.lo),
            Comparison::GreaterOrEqual => (self.lo >= rhs.hi, self.hi >= rhs.lo),
        };
        Self::checked(ScalarType::Bool, i128::from(must), i128::from(may))
    }
}
