//! Concrete LLMLang signatures for the registered SIMD operations.

use super::{validation, Package, Result, Value};

pub(super) struct Operation {
    pub name: &'static str,
    parameters: &'static [&'static str],
    result: &'static str,
}

impl Operation {
    pub fn arity(&self) -> usize {
        self.parameters.len()
    }

    pub fn validate(&self, package: &Package, row: &Value) -> Result<()> {
        let signature = package.function_signature(row).map_err(validation)?.typed;
        let matches = signature["parameters"]
            .as_array()
            .is_some_and(|parameters| {
                parameters.len() == self.parameters.len()
                    && parameters
                        .iter()
                        .zip(self.parameters)
                        .all(|(actual, expected)| actual["type"] == *expected)
            });
        if !llmlang_spg::supports_simd(&package.manifest.language_version)
            || !matches
            || signature["result"] != self.result
            || signature.get("type_parameters").is_some()
        {
            return Err(validation(format!(
                "invalid SIMD primitive signature for {}",
                self.name
            )));
        }
        Ok(())
    }
}

macro_rules! operations {
    ($($name:ident ($($param:literal),*) -> $result:literal);* $(;)?) => {
        pub(super) fn operation(name: &str) -> Option<Operation> {
            match name {
                $(stringify!($name) => Some(Operation {
                    name: stringify!($name), parameters: &[$($param),*], result: $result,
                }),)*
                _ => None,
            }
        }
    };
}

operations! {
    simd_splat_u8x16("U8") -> "Vector<U8,16>";
    simd_splat_i16x8("I16") -> "Vector<I16,8>";
    simd_splat_i32x4("I32") -> "Vector<I32,4>";
    simd_add_wrap_u8x16("Vector<U8,16>", "Vector<U8,16>") -> "Vector<U8,16>";
    simd_add_wrap_i16x8("Vector<I16,8>", "Vector<I16,8>") -> "Vector<I16,8>";
    simd_add_wrap_i32x4("Vector<I32,4>", "Vector<I32,4>") -> "Vector<I32,4>";
    simd_add_sat_u8x16("Vector<U8,16>", "Vector<U8,16>") -> "Vector<U8,16>";
    simd_add_sat_i16x8("Vector<I16,8>", "Vector<I16,8>") -> "Vector<I16,8>";
    simd_shuffle_i32x4("Vector<I32,4>", "U8") -> "Vector<I32,4>";
    simd_load_u8x16("ReadBlock<U8,16>") -> "Vector<U8,16>";
    simd_load_i16x8("ReadBlock<I16,8>") -> "Vector<I16,8>";
    simd_load_i32x4("ReadBlock<I32,4>") -> "Vector<I32,4>";
    simd_store_u8x16("WriteBlock<U8,16>", "Vector<U8,16>") -> "Unit";
    simd_store_i16x8("WriteBlock<I16,8>", "Vector<I16,8>") -> "Unit";
    simd_store_i32x4("WriteBlock<I32,4>", "Vector<I32,4>") -> "Unit";
    simd_shufps_bits_i32x4("Vector<I32,4>", "Vector<I32,4>", "U8") -> "Vector<I32,4>";
    simd_haddpd_bits_i32x4("Vector<I32,4>", "Vector<I32,4>") -> "Vector<I32,4>";
    simd_pshufb_u8x16("Vector<U8,16>", "Vector<U8,16>") -> "Vector<U8,16>";
    simd_mul_wrap_i32x4("Vector<I32,4>", "Vector<I32,4>") -> "Vector<I32,4>";
    simd_crc32c_u32("U32", "U32") -> "U32";
    simd_try_extrq_u64("U64", "U8", "U8") -> "Option<U64>";
}
