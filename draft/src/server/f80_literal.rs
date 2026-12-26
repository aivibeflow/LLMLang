//! Round decimal source literals directly to the x87 extended format.
//! The encoder lives in the SPG library so that the canonical AST literal
//! nodes and the native lowering share one implementation and keep the
//! historical diagnostics byte for byte.

pub(super) fn encode(spelling: &str) -> Result<(u16, u64), &'static str> {
    llmlang_spg::float_literal::encode_f80(spelling)
}
