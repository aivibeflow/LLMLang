//! Exact named source and typed candidate for the current Linux File read loop.

use super::{
    file_transfer::{FileTransfer, Mode, TransferFields},
    DirectCall, AST_ENCODING_VERSION,
};
use crate::{
    invalid,
    structure::{receiver_type, ReceiverMode},
    Result,
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{Block, Expr, Stmt};

mod flow;

const KIND: &str = "file_read_exact_candidate";
/// The nominal File and result plus the exact local reader requirement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FileReadExactCandidate {
    file: String,
    transfer_error: String,
    outcome: String,
    cause: String,
    reader: DirectCall,
    fields: TransferFields,
}

impl FileReadExactCandidate {
    /// Encode the exact suffix and every normal return from this candidate.
    pub(crate) fn canonical_body(&self) -> Result<Value> {
        if self.reader.required_contract_hash != super::file_transfer::read_prefix() {
            return Err(invalid(
                "File read_exact requires the exact local read-prefix contract",
            ));
        }
        if self.fields != TransferFields::published() {
            return Err(invalid("File read_exact requires the ADR-060 result fields"));
        }
        self.pinned_body()
    }

    // For a resolved stream, check_pair binds the contract to the
    // provider's destination. Detached File rows keep the v1 contract.
    pub(super) fn pinned_body(&self) -> Result<Value> {
        crate::check_hash(&self.file)?;
        crate::check_hash(&self.transfer_error)?;
        crate::check_hash(&self.outcome)?;
        crate::check_hash(&self.cause)?;
        self.reader.validate()?;
        self.fields.validate()?;
        let mut ast = json!({"encoding_version": AST_ENCODING_VERSION, "body": {
            "kind": KIND,
            "file": {"struct_impl_hash": self.file},
            "transfer_error": {"struct_impl_hash": self.transfer_error},
            "io_error": {"constant_hash": self.cause},
            "read_outcome": {"constant_hash": self.outcome},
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
        }});
        if self.fields != TransferFields::published() {
            ast["body"]["transfer_fields"] = json!(self.fields);
        }
        Ok(ast)
    }

    /// Reject changes to any typed field or to the closed sequence of outcomes.
    pub(crate) fn from_body(ast: &Value) -> Result<Self> {
        let operation = Self::from_pinned_body(ast)?;
        operation.canonical_body()?;
        Ok(operation)
    }

    pub(super) fn from_pinned_body(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let pin = |value: &Value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid("missing File read_exact candidate pin"))
        };
        let operation = Self {
            fields: TransferFields::decode(body)?,
            outcome: pin(&body["read_outcome"]["constant_hash"])?,
            cause: pin(&body["io_error"]["constant_hash"])?,
            file: pin(&body["file"]["struct_impl_hash"])?,
            transfer_error: pin(&body["transfer_error"]["struct_impl_hash"])?,
            reader: serde_json::from_value(body["reader"]["reference"].clone())?,
        };
        if operation.pinned_body()? != *ast {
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
            || transfer.outcome_constant_hash.as_deref() != Some(self.outcome.as_str())
            || transfer.error_constant_hash != self.cause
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
        || file["name"] == dst["name"]
        || super::binding_ident(file["name"].as_str()?).is_none()
        || super::binding_ident(dst["name"].as_str()?).is_none()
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
    selected_reader: Option<(DirectCall, String)>,
) -> Result<(String, FileReadExactCandidate)> {
    let pair = project_loop(signature, source, selected_reader)?;
    pair.1.canonical_body()?;
    Ok(pair)
}

pub(super) fn project_loop(
    signature: &Value,
    source: &str,
    selected_reader: Option<(DirectCall, String)>,
) -> Result<(String, FileReadExactCandidate)> {
    let (file, transfer_error) = prototype(signature)
        .ok_or_else(|| invalid("File read_exact requires its exact prototype"))?;
    if source.len() > crate::MAX_RECORD {
        return Err(invalid(
            "File read_exact source exceeds the named record budget",
        ));
    }
    let mut actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid named File read_exact source"))?;
    let (reader, path) = match selected_reader {
        Some((reader, name)) => {
            let path = syn::parse_str::<syn::Path>(&name.replace('.', "::"))
                .map_err(|_| invalid("invalid bound reader path"))?;
            (reader, Some(path))
        }
        None => {
            let ReaderTarget::Pinned(reader) = reader_in(&actual)? else {
                return Err(invalid("stored read_exact requires a pinned reader"));
            };
            (reader, None)
        }
    };
    let (outcome, cause) = super::ordinary_run_frame::source_results(&actual)
        .ok_or_else(|| invalid("missing exact read result patterns"))?;
    let mut operation = FileReadExactCandidate {
        fields: TransferFields::published(),
        outcome,
        cause,
        file: file.into(),
        transfer_error: transfer_error.into(),
        reader,
    };
    operation.fields = flow::check(&mut actual, signature, &operation, path.as_ref()).ok_or_else(|| invalid(
        "File read_exact changed its exclusive suffix, progress update or outcome branches",
    ))?;
    operation.pinned_body()?;
    Ok((actual.to_token_stream().to_string(), operation))
}

pub use super::LocalCallTarget as ReaderTarget;

/// Locate only the callee of the advancing loop. This is a lookup key,
/// never authorization to skip projection of its operands and exits.
pub fn reader_target(source: &str) -> Result<ReaderTarget> {
    if source.len() > crate::MAX_RECORD {
        return Err(invalid("read_exact source exceeds the named record budget"));
    }
    reader_in(&syn::parse_str(source).map_err(|_| invalid("invalid read_exact source"))?)
}

fn reader_in(block: &Block) -> Result<ReaderTarget> {
    let fail = || invalid("named File read_exact requires one pinned reader");
    let [_, _, Stmt::Expr(Expr::While(loop_), _), _] = block.stmts.as_slice() else {
        return Err(fail());
    };
    let (value, _) = flow::matched_value(&loop_.body).ok_or_else(fail)?;
    let Expr::Call(call) = value else { return Err(fail()) };
    ReaderTarget::from_call(call, 2).map_err(|_| fail())
}
