//! Exact named source and typed candidate for the current Linux File read loop.

use super::{
    file_transfer::{FileTransfer, Mode},
    DirectCall, AST_ENCODING_VERSION,
};
use crate::{
    invalid,
    structure::{receiver_type, ReceiverMode},
    Result,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, ExprCall, Lit, LitStr, Stmt};

const KIND: &str = "file_read_exact_candidate";
pub(crate) const PREFIX_CONTRACT: &str =
    "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907";
pub(crate) const IO_ERROR: &str =
    "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
pub(crate) const READ_OUTCOME: &str =
    "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";

/// The nominal File and result plus the exact local reader requirement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FileReadExactCandidate {
    file: String,
    transfer_error: String,
    reader: DirectCall,
}

impl FileReadExactCandidate {
    /// Encode the exact suffix and every normal return from this candidate.
    pub(crate) fn canonical_body(&self) -> Result<Value> {
        crate::check_hash(&self.file)?;
        crate::check_hash(&self.transfer_error)?;
        self.reader.validate()?;
        if self.reader.required_contract_hash != PREFIX_CONTRACT {
            return Err(invalid(
                "File read_exact requires the exact local read-prefix contract",
            ));
        }
        Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
            "kind": KIND,
            "file": {"struct_impl_hash": self.file},
            "transfer_error": {"struct_impl_hash": self.transfer_error},
            "io_error": {"constant_hash": IO_ERROR},
            "read_outcome": {"constant_hash": READ_OUTCOME},
            "reader": {"kind": "direct_call", "reference": self.reader},
            "initial_transferred": {"type": "u64", "value": 0},
            "length": {"intrinsic": "slice::len", "parameter": 1, "type": "u64"},
            "guard": "transferred_lt_length",
            "operands": [
                {"exclusive_file_parameter": 0},
                {"exclusive_suffix_parameter": 1, "start": "transferred", "index_type": "usize"}
            ],
            "branches": [
                {"bytes": "advance_by_count"},
                {"eof_or_empty_request": {"cause": "UnexpectedEof", "transferred": "preserve"}},
                {"interrupted": "retry_without_advance"},
                {"other_error": {"cause": "propagate", "transferred": "preserve"}}
            ],
            "normal_completion": "ok_unit",
        }}))
    }

    /// Reject changes to any typed field or to the closed sequence of outcomes.
    pub(crate) fn from_body(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let pin = |value: &Value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid("missing File read_exact candidate pin"))
        };
        let operation = Self {
            file: pin(&body["file"]["struct_impl_hash"])?,
            transfer_error: pin(&body["transfer_error"]["struct_impl_hash"])?,
            reader: serde_json::from_value(body["reader"]["reference"].clone())?,
        };
        if operation.canonical_body()? != *ast {
            return Err(invalid("noncanonical File read_exact candidate body"));
        }
        Ok(operation)
    }

    /// Compare the retained reader and nominal input and outcome against a selected File transfer.
    pub(crate) fn check_reader(
        &self,
        selected: &DirectCall,
        transfer: &FileTransfer,
    ) -> Result<()> {
        self.canonical_body()?;
        transfer.canonical_body()?;
        if *selected != self.reader
            || transfer.mode() != Mode::Read
            || transfer.record_impl_hash != self.file
            || transfer.outcome_constant_hash.as_deref() != Some(READ_OUTCOME)
            || transfer.error_constant_hash != IO_ERROR
        {
            return Err(invalid(
                "File read_exact requires the same File, ReadOutcome and IoError as its reader",
            ));
        }
        Ok(())
    }
}

/// Recognize the safe synchronous File, exclusive byte slice and nominal TransferError.
pub(super) fn prototype(signature: &Value) -> Option<(&str, &str)> {
    let [file, dst] = signature["parameters"].as_array()?.as_slice() else {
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
        || dst["name"] != "dst"
        || dst["type"] != "&mut [U8]"
        || unit != "Unit"
    {
        return None;
    }
    let record_error = error.as_object()?;
    (record_error.len() == 1).then_some((record, record_error.get("struct_impl_hash")?.as_str()?))
}

/// Check authored local-call syntax or recover the same call from stored named text.
pub(crate) fn project_source(
    signature: &Value,
    source: &str,
    selected_reader: Option<DirectCall>,
) -> Result<(String, FileReadExactCandidate)> {
    let (file, transfer_error) = prototype(signature)
        .ok_or_else(|| invalid("File read_exact requires its exact prototype"))?;
    if source.len() > crate::MAX_RECORD {
        return Err(invalid(
            "File read_exact source exceeds the named record budget",
        ));
    }
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid named File read_exact source"))?;
    let stored = selected_reader.is_none();
    let reader = match selected_reader {
        Some(reader) => reader,
        None => reader_in(&actual)?,
    };
    let operation = FileReadExactCandidate {
        file: file.into(),
        transfer_error: transfer_error.into(),
        reader,
    };
    operation.canonical_body()?;
    let implementation = LitStr::new(&operation.reader.impl_hash, proc_macro2::Span::call_site());
    let contract = LitStr::new(
        &operation.reader.required_contract_hash,
        proc_macro2::Span::call_site(),
    );
    let suffix: Expr = parse_quote!(&mut dst[transferred as USize..]);
    let pinned = parse_quote!(call(#implementation, #contract, file, #suffix));
    let named = loop_body(pinned, &operation).to_token_stream().to_string();
    let expected = if stored {
        named.clone()
    } else {
        loop_body(parse_quote!(stdlib::io::read(file, #suffix)), &operation)
            .to_token_stream()
            .to_string()
    };
    let authored = actual.to_token_stream().to_string();
    if authored != expected && (stored || authored != local_suffix_body(&operation)?) {
        return Err(invalid(
            "File read_exact changed its exclusive suffix, progress update or outcome branches",
        ));
    }
    Ok((named, operation))
}

// Authoring sugar only. The whole loop must match, including the sole
// use of the fresh exclusive reborrow and every exit. No local survives
// the call, retry or return. Stored text always uses the direct form.
fn local_suffix_body(operation: &FileReadExactCandidate) -> Result<String> {
    let mut block = loop_body(parse_quote!(stdlib::io::read(file, suffix)), operation);
    let [_, _, Stmt::Expr(Expr::While(repeat), _), _] = block.stmts.as_mut_slice() else {
        return Err(invalid("missing canonical read_exact loop"));
    };
    repeat.body.stmts.insert(
        0,
        parse_quote!(
            let suffix = &mut dst[transferred as USize..];
        ),
    );
    Ok(block.to_token_stream().to_string())
}

fn loop_body(call: Expr, operation: &FileReadExactCandidate) -> Block {
    let outcome = format_ident!("Constant_{READ_OUTCOME}");
    let cause = format_ident!("Constant_{IO_ERROR}");
    let transfer = format_ident!("Record_{}", operation.transfer_error);
    parse_quote!({
        let mut transferred = 0u64;
        let length = slice::len(dst) as U64;
        while transferred < length {
            match #call {
                Ok(#outcome::Bytes(count)) => transferred += count,
                Ok(#outcome::Eof | #outcome::EmptyRequest) =>
                    return Err(#transfer { cause: #cause::UnexpectedEof, transferred, }),
                Err(#cause::Interrupted) => continue,
                Err(cause) => return Err(#transfer { cause, transferred }),
            }
        }
        Ok(())
    })
}

fn reader_in(block: &Block) -> Result<DirectCall> {
    let fail = || invalid("named File read_exact requires one pinned reader");
    let [_, _, Stmt::Expr(Expr::While(loop_), _), _] = block.stmts.as_slice() else {
        return Err(fail());
    };
    let [Stmt::Expr(Expr::Match(branches), _)] = loop_.body.stmts.as_slice() else {
        return Err(fail());
    };
    let Expr::Call(ExprCall { args, .. }) = branches.expr.as_ref() else {
        return Err(fail());
    };
    let literal = |position| match args.iter().nth(position) {
        Some(Expr::Lit(value)) => match &value.lit {
            Lit::Str(literal) => Some(literal.value()),
            _ => None,
        },
        _ => None,
    };
    Ok(DirectCall {
        impl_hash: literal(0).ok_or_else(fail)?,
        required_contract_hash: literal(1).ok_or_else(fail)?,
    })
}
