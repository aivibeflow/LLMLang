//! Concrete prototypes for ordinary File acquisitions and borrowed I/O.
use crate::{invalid, Result};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Operation {
    Stdin,
    Stdout,
    Read,
    WriteAll,
}

impl Operation {
    /// A call keeps the receiver declared by its public interface. The
    /// selected implementation uses this same shape with an exact record.
    pub(super) fn prototype(
        self,
        file: &Value,
        transfer_error: Option<&str>,
        outcome: Option<&str>,
        error: Option<&str>,
    ) -> Result<String> {
        self.bound_prototype(file, transfer_error, outcome, error, ["file", if self == Self::Read { "dst" } else { "src" }])
    }

    /// Keep formal names from the resolved declaration while independently
    /// reconstructing its loan modes and nominal result for the selected role.
    pub(super) fn borrowed_prototype(
        self,
        typed: &Value,
        file: &Value,
        transfer_error: Option<&str>,
        outcome: Option<&str>,
        error: Option<&str>,
    ) -> Result<String> {
        let [receiver, buffer] = operands(typed)?;
        self.bound_prototype(
            file, transfer_error, outcome, error,
            [&receiver.to_string(), &buffer.to_string()],
        )
    }

    pub(super) fn bound_prototype(
        self,
        file: &Value,
        transfer_error: Option<&str>,
        outcome: Option<&str>,
        error: Option<&str>,
        [receiver, buffer]: [&str; 2],
    ) -> Result<String> {
        super::ordinary_run_frame::check_record(file)?;
        if self != Operation::WriteAll {
            crate::check_hash(error.ok_or_else(|| invalid("missing stdio error type"))?)?;
        }
        if self == Operation::Read {
            crate::check_hash(outcome.ok_or_else(|| invalid("missing stdio read outcome"))?)?;
        }
        let file_borrow = json!({"name":receiver, "type": {"borrow":"exclusive", "type":file}});
        let (parameters, values) = match self {
            Operation::Stdin | Operation::Stdout if transfer_error.is_none() => (
                vec![],
                json!([file, {"constant_hash":error}]),
            ),
            Operation::Read if transfer_error.is_none() => (
                vec![file_borrow, json!({"name":buffer,"type":"&mut [U8]"})],
                json!([{"constant_hash":outcome}, {"constant_hash":error}]),
            ),
            Operation::WriteAll => {
                let error = transfer_error
                    .ok_or_else(|| invalid("missing write_all TransferError"))?;
                crate::check_hash(error)?;
                (
                    vec![file_borrow, json!({"name":buffer,"type":"&[U8]"})],
                    json!(["Unit", {"struct_impl_hash":error}]),
                )
            }
            _ => {
                return Err(invalid(
                    "unexpected File I/O result",
                ))
            }
        };
        crate::function_signature_text(
            &json!({"safety":"safe", "parameters":parameters, "result":{"result":values}}),
        )
    }

    pub fn acquisition_descriptor(self) -> Option<u32> {
        match self {
            Self::Stdin => Some(0),
            Self::Stdout => Some(1),
            Self::Read | Self::WriteAll => None,
        }
    }

    pub(super) fn required(self) -> &'static str {
        if self == Self::Read {
            super::file_transfer::read_prefix()
        } else {
            crate::named_function_text::empty_function_contract()
        }
    }

}

fn operands(typed: &Value) -> Result<[syn::Ident; 2]> {
    let invalid_loan = || invalid("expected distinct stdio receiver and byte loan");
    let binding = |idx: usize| typed["parameters"][idx]["name"].as_str()
        .and_then(super::binding_ident).ok_or_else(invalid_loan);
    let pair = [binding(0)?, binding(1)?];
    if pair[0] == pair[1] {
        return Err(invalid_loan());
    }
    Ok(pair)
}
