//! The concrete SIMD value and borrow types for the vector language edition.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimdType {
    Vector,
    ReadBlock,
    WriteBlock,
}

/// Recognize the type constructors reserved for the SIMD edition.
pub fn is_simd_constructor(name: &str) -> bool {
    matches!(name, "Vector" | "ReadBlock" | "WriteBlock")
}

/// Return the constructor, Rust lane type and count for a canonical SIMD type.
pub fn simd_type(version: &str, spelling: &str) -> Option<(SimdType, &'static str, usize)> {
    if !matches!(
        version,
        super::SIMD_LANGUAGE_VERSION | super::STRUCTURE_LANGUAGE_VERSION
    ) {
        return None;
    }
    let (constructor, args) = spelling.strip_suffix('>')?.split_once('<')?;
    let kind = match constructor {
        "Vector" => SimdType::Vector,
        "ReadBlock" => SimdType::ReadBlock,
        "WriteBlock" => SimdType::WriteBlock,
        _ => return None,
    };
    let (lane, count) = match args {
        "U8,16" => ("u8", 16),
        "I16,8" => ("i16", 8),
        "I32,4" => ("i32", 4),
        _ => return None,
    };
    Some((kind, lane, count))
}
