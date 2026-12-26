//! Canonical Linux File write loop with a single exact local writer.

use super::{DirectCall, AST_ENCODING_VERSION};
use crate::{
    constant::source_constant_pin,
    invalid,
    structure::{receiver_type, ReceiverMode},
    Result,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, Lit, LitStr, Pat, Stmt};

/// Exact types and local call of the shared-suffix write loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileWriteAll {
    pub file: String,
    pub error: String,
    pub cause: String,
    pub writer: DirectCall,
}

impl FileWriteAll {
    /// Recognize a stored write loop before replaying its full canonical body.
    pub fn covers(row: &Value) -> bool {
        row["canonical_body"]["body"]["kind"] == "file_write_all"
    }

    /// Commit to the guard, one dependent suffix, progress and both error branches.
    pub fn canonical_body(&self) -> Result<Value> {
        for pin in [&self.file, &self.error, &self.cause] {
            crate::check_hash(pin)?;
        }
        self.writer.validate()?;
        Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
            "kind": "file_write_all", "file": {"struct_impl_hash": self.file},
            "error": {"struct_impl_hash": self.error}, "cause": {"constant_hash": self.cause},
            "writer": {"kind": "direct_call", "reference": self.writer},
            "initial_transferred": 0, "length_parameter": 1,
            "guard": "transferred_lt_length",
            "operands": [{"exclusive_file_parameter": 0}, {"shared_suffix_parameter": 1, "start": "transferred"}],
            "branches": ["advance_by_count", "retry_interrupted", "return_cause_and_transferred", "complete"],
        }}))
    }

    /// Reject any altered loop shape, nominal pin or call representation on decode.
    pub fn from_body(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let pin = |value: &Value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid("missing File write_all pin"))
        };
        let result = Self {
            file: pin(&body["file"]["struct_impl_hash"])?,
            error: pin(&body["error"]["struct_impl_hash"])?,
            cause: pin(&body["cause"]["constant_hash"])?,
            writer: serde_json::from_value(body["writer"]["reference"].clone())?,
        };
        if result.canonical_body()? != *ast {
            return Err(invalid("noncanonical File write_all body"));
        }
        Ok(result)
    }
}

/// Recognize the exact nominal File borrow, byte slice and transfer-error result.
pub fn prototype(signature: &Value) -> Option<(&str, &str)> {
    let [file, src] = signature["parameters"].as_array()?.as_slice() else {
        return None;
    };
    let (record, ReceiverMode::Exclusive) = receiver_type(&file["type"])? else {
        return None;
    };
    let [unit, error] = signature["result"]["result"].as_array()?.as_slice() else {
        return None;
    };
    if signature["safety"] != "safe"
        || signature.get("callable_kind").is_some()
        || signature.get("type_parameters").is_some()
        || file["name"] != "file"
        || src["name"] != "src"
        || src["type"] != "&[U8]"
        || unit != "Unit"
    {
        return None;
    }
    let object = error.as_object()?;
    (object.len() == 1).then_some((record, object.get("struct_impl_hash")?.as_str()?))
}

/// Check the authored qualified call or replay its explicit pinned spelling from storage.
pub fn project_source(
    signature: &Value,
    source: &str,
    writer: Option<DirectCall>,
) -> Result<(String, FileWriteAll)> {
    let (file, error) = prototype(signature)
        .ok_or_else(|| invalid("File write_all requires its exact prototype"))?;
    for pin in [file, error] {
        crate::check_hash(pin)?;
    }
    let block: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid named File write_all source"))?;
    let (cause, invocation) = loop_site(&block)?;
    let error_type = format_ident!("Record_{}", error);
    let cause_type = format_ident!("Constant_{}", cause);
    let (writer, authored) = match writer {
        Some(writer) => (writer, true),
        None => (direct_writer(invocation)?, false),
    };
    writer.validate()?;
    let implementation = LitStr::new(&writer.impl_hash, proc_macro2::Span::call_site());
    let contract = LitStr::new(
        &writer.required_contract_hash,
        proc_macro2::Span::call_site(),
    );
    // Stored calls are also legal author input, but only for the exact
    // implementation and contract selected for this package. Never let
    // hashes from the submitted text replace the resolved writer.
    let direct = parse_quote!(call(#implementation, #contract, file, &src[transferred as USize..]));
    let named = loop_body(direct, &error_type, &cause_type)
        .to_token_stream()
        .to_string();
    let actual = block.to_token_stream().to_string();
    if actual != named {
        let qualified = parse_quote!(stdlib::io::write(file, &src[transferred as USize..]));
        if !authored
            || actual
                != loop_body(qualified, &error_type, &cause_type)
                    .to_token_stream()
                    .to_string()
        {
            return Err(invalid(
                "File write_all changed its writer, shared suffix, progress update or error branches",
            ));
        }
    }
    Ok((
        named,
        FileWriteAll {
            file: file.into(),
            error: error.into(),
            cause,
            writer,
        },
    ))
}

/// Construct the checked loop scaffold without interpreting its provider result.
pub(super) fn loop_body(call: Expr, error: &syn::Ident, cause: &syn::Ident) -> Block {
    parse_quote!({
        let mut transferred = 0u64;
        let length = slice::len(src) as U64;
        while transferred < length {
            match #call {
                Ok(count) => transferred += count,
                Err(#cause::Interrupted) => continue,
                Err(cause) => return Err(#error { cause, transferred }),
            }
        }
        Ok(())
    })
}

/// Read the single match and exact errno enum from the retry arm.
fn loop_site(block: &Block) -> Result<(String, &syn::ExprCall)> {
    let fail = || invalid("File write_all requires its single loop and Interrupted arm");
    let [_, _, Stmt::Expr(Expr::While(loop_), _), _] = block.stmts.as_slice() else {
        return Err(fail());
    };
    let [Stmt::Expr(Expr::Match(branches), _)] = loop_.body.stmts.as_slice() else {
        return Err(fail());
    };
    let [_, retry, _] = branches.arms.as_slice() else {
        return Err(fail());
    };
    let Pat::TupleStruct(retry) = &retry.pat else {
        return Err(fail());
    };
    let Some(Pat::Path(path)) = retry.elems.first() else {
        return Err(fail());
    };
    let name = path
        .path
        .segments
        .first()
        .ok_or_else(fail)?
        .ident
        .to_string();
    let cause = source_constant_pin(&name).ok_or_else(fail)?;
    let Expr::Call(call) = branches.expr.as_ref() else {
        return Err(fail());
    };
    Ok((cause.into(), call))
}

/// Read the immutable implementation and contract pins from the stored call.
fn direct_writer(call: &syn::ExprCall) -> Result<DirectCall> {
    let fail = || invalid("named File write_all requires exactly one pinned writer");
    let text = |index| -> Result<String> {
        let Some(Expr::Lit(value)) = call.args.iter().nth(index) else {
            return Err(fail());
        };
        let Lit::Str(literal) = &value.lit else {
            return Err(fail());
        };
        Ok(literal.value())
    };
    Ok(DirectCall {
        impl_hash: text(0)?,
        required_contract_hash: text(1)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{named_function_text::NamedFunctionText, semantic_identity::SemanticFunction};

    #[test]
    fn named_write_all_restores_the_exact_loop_and_writer_from_wire() {
        let manifest = super::super::file_acquisition::manifest();
        let functions: Vec<Value> =
            serde_json::from_str(include_str!("../../../packages/stdlib/functions.json")).unwrap();
        let archived = functions
            .iter()
            .find(|row| {
                row["implHash"]
                    == "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504"
            })
            .unwrap();
        let signatures: Vec<Value> = serde_json::from_str(include_str!(
            "../../../packages/stdlib/function_signatures.json"
        ))
        .unwrap();
        let prototype = signatures
            .iter()
            .find(|row| row["functionSignatureHash"] == archived["functionSignatureHash"])
            .unwrap();
        let signature = crate::parse_function_signature(
            &manifest,
            prototype["functionSignatureContent"].as_str().unwrap(),
        )
        .unwrap();
        let source = archived["canonicalBody"]
            .as_str()
            .unwrap()
            .replace("Usize", "USize");
        let writer = DirectCall {
            impl_hash: "ab".repeat(32),
            required_contract_hash: "cd".repeat(32),
        };
        let (named, ast) =
            NamedFunctionText::from_file_write_all(&source, &signature, writer.clone()).unwrap();
        let replay = named.text.replacen("while", "/* replay */ while", 1);
        let (again, body) =
            NamedFunctionText::from_file_write_all(&replay, &signature, writer.clone()).unwrap();
        assert_eq!((again, body), (named.clone(), ast.clone()));
        for pin in [&writer.impl_hash, &writer.required_contract_hash] {
            let stale = replay.replace(pin, &"fe".repeat(32));
            assert_ne!(stale, replay);
            assert!(
                NamedFunctionText::from_file_write_all(&stale, &signature, writer.clone()).is_err()
            );
        }
        named.check_signature(&signature).unwrap();
        let operation = FileWriteAll::from_body(&ast).unwrap();
        assert_eq!(operation.writer, writer);
        assert!(named
            .text
            .contains(&format!("call (\"{}\"", writer.impl_hash)));
        let signature_pin = crate::Package::empty(manifest)
            .stage_function_signature(&signature.typed)
            .unwrap();
        let mut function = SemanticFunction::new(
            &signature_pin,
            ast,
            &writer.required_contract_hash,
            "x86_64",
            "linux",
        )
        .unwrap();
        function.named_text = Some(named);
        let row = function.to_row().unwrap();
        let encoded =
            crate::record::encode_unified_function_row(&function.impl_hash, &row).unwrap();
        assert_eq!(
            crate::record::decode_unified_function_row(&encoded).unwrap(),
            (function.impl_hash.clone(), row)
        );

        let mut altered = operation;
        altered.writer.impl_hash = "ef".repeat(32);
        let mut forged = SemanticFunction::new(
            &signature_pin,
            altered.canonical_body().unwrap(),
            &writer.required_contract_hash,
            "x86_64",
            "linux",
        )
        .unwrap();
        forged.named_text = function.named_text;
        assert!(forged.validate().is_err());
        for (from, to) in [
            ("transferred as USize", "0u64 as USize"),
            ("+= count", "-= count"),
            ("=> continue", "=> break"),
        ] {
            let changed = source.replace(from, to);
            assert_ne!(source, changed);
            assert!(
                NamedFunctionText::from_file_write_all(&changed, &signature, writer.clone())
                    .is_err()
            );
        }
    }
}
