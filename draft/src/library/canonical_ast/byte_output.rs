//! Named, capacity-checked output routines for current Linux consumers.
use super::AST_ENCODING_VERSION;
use crate::{
    invalid,
    named_function_text::{NamedFunctionText, TEXT_VERSION},
    Result,
};
use quote::ToTokens;
use serde_json::{json, Value};

pub(crate) fn template(role: &str) -> Result<String> {
    let records: Value = serde_json::from_str(include_str!("byte_output/templates.json"))?;
    records[role]["canonicalBody"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| invalid("missing bounded output template"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Join,
    Errno,
}

impl Operation {
    pub fn prototype(self) -> &'static str {
        match self {
            Self::Join => {
                r#"(values: Sequence<ByteVec>, separator: U8, spare: USize) -> {"result":["Allocation<U8>","U8"]}"#
            }
            Self::Errno => r#"(errno: I64, dst: "&mut [U8]") -> USize"#,
        }
    }
    pub fn predicate(self) -> &'static str {
        match self {
            Self::Join => "joins_reserved_bytes(values, separator, spare)",
            Self::Errno => "writes_errno_message(errno, dst)",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Join => "stdlib.join",
            Self::Errno => "libc.errno_message",
        }
    }
    pub fn recognize(prototype: &str) -> Option<Self> {
        [Self::Join, Self::Errno]
            .into_iter()
            .find(|op| op.prototype() == prototype)
    }
    pub fn decode(ast: &Value) -> Option<Self> {
        match ast["body"]["kind"].as_str()? {
            "reserved_byte_join" => Some(Self::Join),
            "bounded_errno_message" => Some(Self::Errno),
            _ => None,
        }
    }
    pub fn body(self) -> Value {
        let body = match self {
            Self::Join => json!({
               "kind":"reserved_byte_join","parameters":["shared_byte_vectors","u8","usize"],
               "measure":{"initial":"spare","order":["separator_between","segment_length"],"overflow":1},
               "reservation":{"element":"u8","capacity":"measured","denied":2},
               "initialize":["separator_between","segment_bytes"],"push_failure":3,
               "return":"move_initialized_owner"
            }),
            Self::Errno => json!({
               "kind":"bounded_errno_message","parameters":["i64","exclusive_bytes"],
               "magnitude":"negate_incremented_then_add_one_unsigned",
               "scratch":{"bytes":19,"radix":10,"zero":48,"order":"least_significant_first_from_end"},
               "segments":[b"Error: Kernel(Errno(","negative_sign","scratch_suffix",b"))\n"],
               "short":"return_zero_before_store","return":"initialized_length"
            }),
        };
        json!({"encoding_version":AST_ENCODING_VERSION,"body":body})
    }
    pub fn named(self, source: &str) -> Result<NamedFunctionText> {
        let template = match self {
            Self::Join => template("join")?,
            Self::Errno => template("errno")?,
        };
        let normalize = |s: &str| {
            syn::parse_str::<syn::Block>(s)
                .map(|b| b.to_token_stream().to_string())
                .map_err(|_| invalid("invalid bounded output syntax"))
        };
        let text = normalize(source)?;
        if text != normalize(&template)? {
            return Err(invalid(
                "changed output measurement, reservation, ownership or byte order",
            ));
        }
        Ok(NamedFunctionText {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(self.prototype().into()),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        })
    }
}
