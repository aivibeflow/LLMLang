//! Partial operations. The proof reader must discharge the domain on the
//! reaching path. The canonical body records the operation, not that proof.
use super::{BodyType, FloatType, WordType};
use serde::{Deserialize, Serialize};

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardedFloat {
    ExactF32ToI32,
    ExactF64ToI64,
    F16cWiden,
    F16cNarrowNearestEven,
    F16cSqrtThroughF32NearestEven,
}

impl GuardedFloat {
    pub fn template(text: &str) -> Option<Self> {
        match text {
            "vcvtph2ps" => Some(Self::F16cWiden),
            "vcvtps2ph" => Some(Self::F16cNarrowNearestEven),
            "vcvtph2ps; sqrtss; vcvtps2ph" => Some(Self::F16cSqrtThroughF32NearestEven),
            _ => None,
        }
    }

    pub fn signature(self) -> (FloatType, BodyType) {
        use FloatType::{F16, F32, F64};
        match self {
            Self::ExactF32ToI32 => (F32, WordType::I32.body_type()),
            Self::ExactF64ToI64 => (F64, WordType::I64.body_type()),
            Self::F16cWiden => (F16, BodyType::Float(F32)),
            Self::F16cNarrowNearestEven => (F32, BodyType::Float(F16)),
            Self::F16cSqrtThroughF32NearestEven => (F16, BodyType::Float(F16)),
        }
    }
}
