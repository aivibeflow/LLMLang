//! Two-pass byte join with a retained copy provider and a shared abort edge.
use super::{DirectCall, PackageCall, AST_ENCODING_VERSION};
use crate::{
    invalid,
    named_function_text::{NamedFunctionText, ScalarReference, TEXT_VERSION},
    Result,
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub const KIND: &str = "checked_byte_join";
pub const SIGNATURE: &str = "(values: Sequence<ByteVec>, separator: U8) -> ByteVec";

fn body(append: DirectCall, trap: PackageCall) -> Result<Value> {
    append.validate()?;
    super::vector_clone_body(trap.clone())?;
    Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
        "kind": KIND, "parameters":["Sequence<ByteVec>","U8"],"result":"ByteVec",
        "measure":{"type":"USize","initial":0,"checked_add":["separator_between","segment_length"]},
        "reserve":{"type":"Allocation<U8>","capacity":"measured"},
        "separator":{"between_only":true,"parameter":1,"operation":"allocation::push"},
        "copy":{"kind":"interface_call","reference":append,"destination":"exclusive_output","source":"shared_segment"},
        "failure_sites":["separator_overflow","length_overflow","separator_push","append"],
        "on_failure":{"kind":"package_call","reference":trap},
        "return":"allocation::into_values"
    }}))
}

pub(super) fn canonical(ast: &Value) -> Result<Value> {
    let node = &ast["body"];
    let checked = body(
        serde_json::from_value(node["copy"]["reference"].clone())?,
        serde_json::from_value(node["on_failure"]["reference"].clone())?,
    )?;
    if &checked != ast {
        return Err(invalid("changed byte join plan"));
    }
    Ok(checked)
}

pub fn project(
    source: &str,
    append: DirectCall,
    trap: PackageCall,
) -> Result<(NamedFunctionText, Value)> {
    let expected: Block = parse_quote!({
        let maximum: USize = !0usize;
        let mut capacity: USize = 0;
        let mut has_previous = false;
        for value in values {
            if has_previous {
                if capacity == maximum {
                    builtin::trap();
                }
                capacity = capacity + 1;
            }
            let count = slice::len(value);
            if count > maximum - capacity {
                builtin::trap();
            }
            capacity = capacity + count;
            has_previous = true;
        }
        let mut output: Allocation<U8> = allocation::values(capacity);
        has_previous = false;
        for value in values {
            if has_previous {
                if let Err(_) = allocation::push(&mut output, separator) {
                    builtin::trap();
                }
            }
            if !stdlib::append_bytes(&mut output, value) {
                builtin::trap();
            }
            has_previous = true;
        }
        allocation::into_values(output)
    });
    let parsed: Block = syn::parse_str(source).map_err(|_| invalid("invalid byte join source"))?;
    let text = parsed.to_token_stream().to_string();
    if text != expected.to_token_stream().to_string() {
        return Err(invalid("changed byte join measurement, copy or ownership"));
    }
    let ast = body(append.clone(), trap.clone())?;
    let [_, signature] = super::c_string::provider_signatures();
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![trap],
            scalar_signature: Some(SIGNATURE.into()),
            scalar_references: vec![ScalarReference::RecordDirect {
                reference: append,
                signature,
            }],
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        ast,
    ))
}

pub(crate) fn replay(named: &NamedFunctionText) -> Result<Value> {
    let ([ScalarReference::RecordDirect { reference, .. }], [trap]) = (
        named.scalar_references.as_slice(),
        named.package_references.as_slice(),
    ) else {
        return Err(invalid("missing byte join references"));
    };
    let (expected, ast) = project(&named.text, reference.clone(), trap.clone())?;
    if &expected != named {
        return Err(invalid("changed byte join references"));
    }
    Ok(ast)
}
