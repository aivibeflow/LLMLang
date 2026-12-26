//! Check the complete named File forms independently of native provider evidence.
//! This is a source-level operation, never an admitted semantic function.
use super::{
    darwin_file_close, darwin_file_open, darwin_file_transfer::Mode,
    darwin_stdio_acquisition::Stream, file_read_exact, file_release, file_seek, file_write_all,
};
use crate::{invalid, FunctionSignature, Result};
use quote::{format_ident, ToTokens};
use serde::Serialize;
use serde_json::json;
use syn::{parse_quote, Block};

const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
const FROM: &str = "588c24721a1c1577df8dd71a2d227cbb0db45b07af1ed09f2e10cbd8f5f7c64a";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Dispose,
    Stdin,
    Stdout,
    Stderr,
    Read,
    Write,
    Close,
    Seek,
    Open,
    WriteAll,
    ReadExact,
}

impl Operation {
    /// Retain package calls separately from unresolved local methods and implicit cleanup.
    pub fn providers(self) -> &'static [&'static str] {
        use Operation::*;
        match self {
            Dispose => &["close"],
            Stdin | Stdout | Stderr => &["duplicate", "get_flags", "errno_location"],
            Open => &["open", "stat", "fstat", "errno_location"],
            Read => &["read", "errno_location"],
            Write => &["write", "errno_location"],
            Close => &["close", "errno_location"],
            Seek => &["lseek", "errno_location"],
            WriteAll | ReadExact => &[],
        }
    }

    fn block(self, file: &str, transfer: &str) -> Block {
        use Operation::*;
        let size = format_ident!("USize");
        match self {
            Dispose => file_release::darwin_block(),
            Stdin => Stream::Stdin.source_block(file),
            Stdout => Stream::Stdout.source_block(file),
            Stderr => Stream::Stderr.source_block(file),
            Read => Mode::Read.source_block(),
            Write => Mode::Write.source_block(),
            Close => darwin_file_close::source_block(),
            Seek => file_seek::darwin_block(),
            Open => darwin_file_open::source_block(file, &size),
            ReadExact => file_read_exact::source_block(transfer, &size),
            WriteAll => file_write_all::loop_body(
                parse_quote!(stdlib::io::write(file, &src[transferred as USize..])),
                &format_ident!("Record_{transfer}"),
                &format_ident!("Constant_{ERROR}"),
            ),
        }
    }
}

/// Check nominal Result payloads, exclusive versus consuming receivers and
/// every statement, including the unsafe boundary and early returns. The
/// grammar is closed. Whitespace and comments are absent from its rendering.
pub fn project(
    signature: &FunctionSignature,
    source: &str,
    file: &str,
    options: &str,
    transfer: &str,
) -> Result<(Operation, String)> {
    use Operation::*;
    for pin in [file, options, transfer] {
        crate::check_hash(pin)?;
    }
    if source.len() > 8192 {
        return Err(invalid(
            "Darwin File source exceeds the closed operation budget",
        ));
    }
    let block: Block = syn::parse_str(source).map_err(|_| invalid("invalid Darwin File source"))?;
    let text = block.to_token_stream().to_string();
    let record = json!({"struct_impl_hash": file});
    let borrowed = json!({"borrow": "exclusive", "type": record});
    let error = json!({"constant_hash": ERROR});
    let transfer_error = json!({"struct_impl_hash": transfer});
    let mut matched = false;
    for op in [
        Dispose, Stdin, Stdout, Stderr, Read, Write, Close, Seek, Open, WriteAll, ReadExact,
    ] {
        let (params, success, failure) = match op {
            Dispose => (format!("self: {borrowed}"), json!("Unit"), None),
            Stdin | Stdout | Stderr => (String::new(), record.clone(), Some(&error)),
            Open => (
                format!(
                    "path: ByteSlice, options: {}",
                    json!({"struct_impl_hash":options})
                ),
                record.clone(),
                Some(&error),
            ),
            Close => (format!("file: {record}"), json!("Unit"), Some(&error)),
            Seek => (
                format!("file: {borrowed}, from: {}", json!({"constant_hash":FROM})),
                json!("U64"),
                Some(&error),
            ),
            Read => (
                format!(r#"file: {borrowed}, dst: "&mut [U8]""#),
                json!({"constant_hash":OUTCOME}),
                Some(&error),
            ),
            Write => (
                format!(r#"file: {borrowed}, src: "&[U8]""#),
                json!("U64"),
                Some(&error),
            ),
            ReadExact => (
                format!(r#"file: {borrowed}, dst: "&mut [U8]""#),
                json!("Unit"),
                Some(&transfer_error),
            ),
            WriteAll => (
                format!(r#"file: {borrowed}, src: "&[U8]""#),
                json!("Unit"),
                Some(&transfer_error),
            ),
        };
        let result = failure
            .map(|e| json!({"result":[success,e]}).to_string())
            .unwrap_or_else(|| "Unit".into());
        let expected = crate::parse_function_signature(
            &super::file_acquisition::manifest(),
            &format!("safe ({params}) -> {result}"),
        )?;
        if expected.typed == signature.typed {
            matched = true;
            let canonical = op.block(file, transfer).to_token_stream().to_string();
            if canonical == text {
                return Ok((op, canonical));
            }
        }
    }
    Err(invalid(if matched {
        "changed Darwin File operation body"
    } else {
        "unsupported Darwin File signature"
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn current_darwin_file_forms_keep_all_branches_and_nominal_types() {
        let signatures: Vec<Value> = serde_json::from_str(include_str!(
            "../../../packages/stdlib/function_signatures.json"
        ))
        .unwrap();
        let functions: Vec<Value> =
            serde_json::from_str(include_str!("../../../packages/stdlib/functions.json")).unwrap();
        let records: Vec<Value> =
            serde_json::from_str(include_str!("../../../packages/stdlib/structures.json")).unwrap();
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../build/server/tests/fixtures/darwin_publication.json"
        ))
        .unwrap();
        let current = &fixture["stdlib"]["structures"];
        let relocate = |mut text: String| {
            for row in &records {
                let record = &row["canonicalDeclaration"];
                if record["resource"]["profile"] == "linux_file_descriptor" {
                    continue;
                }
                if let Some(pin) = current[record["name"].as_str().unwrap()].as_str() {
                    text = text.replace(row["structImplHash"].as_str().unwrap(), pin);
                }
            }
            text.replace("Usize", "USize")
        };
        let record = |name: &str| current[name].as_str().unwrap();
        let mut seen = Vec::new();
        for row in functions
            .iter()
            .filter(|f| f["arch"] == "aarch64" && f["os"] == "macos")
        {
            let sig = signatures
                .iter()
                .find(|s| s["functionSignatureHash"] == row["functionSignatureHash"])
                .unwrap();
            let parsed = crate::parse_function_signature(
                &super::super::file_acquisition::manifest(),
                &relocate(sig["functionSignatureContent"].as_str().unwrap().into()),
            )
            .unwrap();
            let source = relocate(row["canonicalBody"].as_str().unwrap().into());
            let check = |input: &str| {
                project(
                    &parsed,
                    input,
                    record("stdlib.File"),
                    record("stdlib.OpenOptions"),
                    record("stdlib.TransferError"),
                )
            };
            let (op, named) = check(&source).unwrap_or_else(|err| panic!("{err}: {source}"));
            assert_eq!(
                check(&format!(" /* comment */ {named}")).unwrap(),
                (op, named)
            );
            assert!(check(&source.replacen('{', "{ return; ", 1)).is_err());
            assert!(!seen.contains(&op));
            seen.push(op);
        }
        assert_eq!(seen.len(), 11);
    }
}
