//! Lower and compare the checked Linux File write loop.

use crate::{hash, native, native_constant, native_record, validation, Result};
use llmlang_spg::canonical_ast::file_write_all::FileWriteAll;
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, ItemFn};

/// Bind the emitted Rust item to the exact writer and checked source query.
pub(super) fn comparison(operation: &FileWriteAll, source: &Value) -> Result<Value> {
    let file = native_record::symbol(&operation.file);
    let error = native_record::symbol(&operation.error);
    let cause = native_constant::symbol(&operation.cause);
    let write = native::source_symbol(&operation.writer.impl_hash);
    let item: ItemFn = parse_quote! {
        pub(crate) fn checked_file_write_all(file: &mut #file, src: &[u8])
            -> core::result::Result<core::result::Result<(), #error>, LlmlangError>
        {
            let mut transferred = 0u64;
            let length = src.len() as u64;
            while transferred < length {
                match #write(file, &src[transferred as usize..])? {
                    Ok(count) => {
                        if count == 0 || count > length - transferred {
                            return Err(LlmlangError::InvalidInput);
                        }
                        transferred += count;
                    }
                    Err(#cause::Interrupted) => continue,
                    Err(cause) => return Ok(Err(#error { cause, transferred })),
                }
            }
            Ok(Ok(()))
        }
    };
    check_item(operation, &item)?;
    let mut native = json!({
        "status": "CHECKED_RUST_COMPARISON",
        "scope": native::LINUX_X86_64,
        "caller_impl_hash": source["caller_impl_hash"],
        "source_query_hash": source["query_hash"],
        "writer_query_hash": source["writer_query_hash"],
        "writer_native_hash": source["writer_native_hash"],
        "writer": operation.writer,
        "rust_source": item.to_token_stream().to_string(),
    });
    native["query_hash"] = json!(hash(&("llmlang-file-write-all-rust/v1", &native))?);
    Ok(native)
}

/// Check the complete signature, writer call, suffix and result handling against the source roles.
pub(crate) fn check_item(operation: &FileWriteAll, item: &ItemFn) -> Result<()> {
    let expected: ItemFn = syn::parse_str(&format!(
        r#"
        pub(crate) fn checked_file_write_all(file: &mut Record_{file}, src: &[u8])
            -> core::result::Result<core::result::Result<(), Record_{error}>, LlmlangError>
        {{
            let mut transferred = 0u64;
            let length = src.len() as u64;
            while transferred < length {{
                match llmlang_source_{writer}(file, &src[transferred as usize..])? {{
                    Ok(count) => {{
                        if count == 0 || count > length - transferred {{
                            return Err(LlmlangError::InvalidInput);
                        }}
                        transferred += count;
                    }}
                    Err(Constant_{cause}::Interrupted) => continue,
                    Err(cause) => return Ok(Err(Record_{error} {{ cause, transferred }})),
                }}
            }}
            Ok(Ok(()))
        }}
        "#,
        file = operation.file,
        writer = operation.writer.impl_hash,
        error = operation.error,
        cause = operation.cause,
    ))
    .map_err(validation)?;
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(
            "emitted File write_all differs from the checked Rust translation",
        ));
    }
    Ok(())
}
