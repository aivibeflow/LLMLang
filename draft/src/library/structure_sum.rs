//! Fixed-width sum members of unified records. Use the declaration enum
//! convention (u32 discriminant followed by a payload union), never the
//! host language's in-memory Option or Result representation.
use crate::canonical_ast::{parse_unified_body_type_annotation_in, BodyType};
use crate::named_function_text::parametric_sum::{compact_signature_type, signature_annotation};

pub fn sum_field(kind: &str) -> Option<BodyType> {
    if !kind.starts_with("Option<") && !kind.starts_with("Result<") {
        return None;
    }
    let ty = parse_unified_body_type_annotation_in(&signature_annotation(kind), &[]).ok()?;
    if compact_signature_type(&ty.unified_annotation().ok()?) != kind {
        return None;
    }
    geometry(&ty)?;
    Some(ty)
}

fn geometry(ty: &BodyType) -> Option<(u64, u64)> {
    let (size, align) = match ty {
        BodyType::Scalar(_) => {
            let (_, size, align) = crate::c_scalar_type(&ty.unified_annotation().ok()?)?;
            return Some((size, align));
        }
        BodyType::Option(item) => geometry(item)?,
        BodyType::Result(ok, err) => {
            let (a, x) = geometry(ok)?;
            let (b, y) = geometry(err)?;
            (a.max(b), x.max(y))
        }
        _ => return None,
    };
    let union = crate::c_abi::record_layout([(size, align)]).ok()?;
    let layout = crate::c_abi::record_layout([(4, 4), (union.size, union.alignment)]).ok()?;
    Some((layout.size, layout.alignment))
}

/// Admitted byte size and alignment of an exact tagged member.
pub fn sum_geometry(kind: &str) -> Option<(u64, u64)> {
    geometry(&sum_field(kind)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn record_case_sum_field_layout() {
        assert_eq!(sum_geometry("Option<Bool>"), Some((8, 4)));
        assert_eq!(sum_geometry("Result<Option<I32>,U64>"), Some((16, 8)));
        assert_eq!(sum_geometry("Option<Result<I64,Bool>>"), Some((24, 8)));
        for kind in [
            "I32",
            "Option<T>",
            "Result<X,Bool>",
            "Result<I32, Bool>",
            "Option<UWord>",
            "Option<F32>",
        ] {
            assert!(sum_field(kind).is_none(), "{kind}");
        }
    }
}
