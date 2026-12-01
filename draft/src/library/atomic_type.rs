//! Concrete atomic types for the first native memory profile.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AtomicType {
    Cell,
    Borrow,
    Comparison,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AtomicLane {
    pub language: &'static str,
    pub rust: &'static str,
    pub backend: &'static str,
    pub bits: u8,
}

pub fn atomic_lane(name: &str) -> Option<AtomicLane> {
    let (language, rust, backend, bits) = match name {
        "Bool" => ("Bool", "bool", "AtomicBool", 8),
        "I8" => ("I8", "i8", "AtomicI8", 8),
        "U8" => ("U8", "u8", "AtomicU8", 8),
        "I16" => ("I16", "i16", "AtomicI16", 16),
        "U16" => ("U16", "u16", "AtomicU16", 16),
        "I32" => ("I32", "i32", "AtomicI32", 32),
        "U32" => ("U32", "u32", "AtomicU32", 32),
        "I64" => ("I64", "i64", "AtomicI64", 64),
        "U64" => ("U64", "u64", "AtomicU64", 64),
        _ => return None,
    };
    Some(AtomicLane {
        language,
        rust,
        backend,
        bits,
    })
}

pub fn is_atomic_constructor(name: &str) -> bool {
    matches!(name, "Atomic" | "AtomicRef" | "AtomicCompare")
}

pub fn atomic_type(version: &str, spelling: &str) -> Option<(AtomicType, AtomicLane)> {
    if version != super::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return None;
    }
    let (constructor, lane) = spelling.split_once('<')?;
    let lane = atomic_lane(lane.strip_suffix('>')?)?;
    let constructor = match constructor {
        "Atomic" => AtomicType::Cell,
        "AtomicRef" => AtomicType::Borrow,
        "AtomicCompare" => AtomicType::Comparison,
        _ => return None,
    };
    Some((constructor, lane))
}
