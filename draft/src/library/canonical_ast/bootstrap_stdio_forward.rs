//! Typed comparison envelope for the active Linux bootstrap stdio tail calls.
use super::{file_acquisition, PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, semantic_identity, FunctionSignature, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "bootstrap_stdio_forward_candidate";
const STDIN_KIND: &str = "bootstrap_stdin_forward";

/// Recognize the only ordinary forwarding operation currently admitted.
pub fn is_stdin(ast: &Value) -> bool {
    ast["body"]["kind"] == STDIN_KIND
}

pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let forward = Forward::from_body(ast)?;
    if is_stdin(ast) {
        forward.stdin_body()
    } else {
        forward.canonical_body()
    }
}
pub const IO_ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
pub const READ_OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
pub const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const READ_PREFIX: &str = "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Operation {
    Stdin,
    Stdout,
    Read,
    WriteAll,
}

impl Operation {
    pub fn interface(self) -> &'static str {
        match self {
            Self::Stdin => "stdlib.io.stdin",
            Self::Stdout => "stdlib.io.stdout",
            Self::Read => "stdlib.io.read",
            Self::WriteAll => "stdlib.io.write_all",
        }
    }

    pub fn from_interface(name: &str) -> Option<Self> {
        [Self::Stdin, Self::Stdout, Self::Read, Self::WriteAll]
            .into_iter()
            .find(|operation| operation.interface() == name)
    }

    pub fn source(self) -> Block {
        match self {
            Self::Stdin => parse_quote!({ stdlib::io::stdin() }),
            Self::Stdout => parse_quote!({ stdlib::io::stdout() }),
            Self::Read => parse_quote!({ stdlib::io::read(file, dst) }),
            Self::WriteAll => parse_quote!({ stdlib::io::write_all(file, src) }),
        }
    }

    pub fn canonical_source(self) -> String {
        self.source().to_token_stream().to_string()
    }

    fn role(self) -> &'static str {
        match self {
            Self::Stdin | Self::Stdout => "return_owned_file",
            Self::Read => "forward_exclusive_byte_borrow",
            Self::WriteAll => "forward_shared_byte_borrow",
        }
    }

    fn required(self) -> &'static str {
        if self == Self::Read {
            READ_PREFIX
        } else {
            EMPTY
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Forward {
    pub operation: Operation,
    pub call: PackageCall,
    pub file: String,
    pub transfer_error: Option<String>,
}

impl Forward {
    pub fn checked_signature(&self) -> Result<String> {
        crate::check_hash(&self.file)?;
        let file_borrow = json!({"name":"file", "type": {"borrow":"exclusive", "type":{"struct_impl_hash":self.file}}});
        let (parameters, values) = match self.operation {
            Operation::Stdin | Operation::Stdout if self.transfer_error.is_none() => (
                vec![],
                json!([{"struct_impl_hash":self.file}, {"constant_hash":IO_ERROR}]),
            ),
            Operation::Read if self.transfer_error.is_none() => (
                vec![file_borrow, json!({"name":"dst","type":"&mut [U8]"})],
                json!([{"constant_hash":READ_OUTCOME}, {"constant_hash":IO_ERROR}]),
            ),
            Operation::WriteAll => {
                let error = self
                    .transfer_error
                    .as_deref()
                    .ok_or_else(|| invalid("missing write_all TransferError"))?;
                crate::check_hash(error)?;
                (
                    vec![file_borrow, json!({"name":"src","type":"&[U8]"})],
                    json!(["Unit", {"struct_impl_hash":error}]),
                )
            }
            _ => {
                return Err(invalid(
                    "unexpected bootstrap stdio forwarding nominal result",
                ))
            }
        };
        crate::function_signature_text(
            &json!({"safety":"safe", "parameters":parameters, "result":{"result":values}}),
        )
    }

    pub fn project(source: &str, signature: &FunctionSignature, call: PackageCall) -> Result<Self> {
        let operation = Operation::from_interface(&call.qualified_interface)
            .ok_or_else(|| invalid("unknown bootstrap stdio forward"))?;
        let actual: Block =
            syn::parse_str(source).map_err(|_| invalid("invalid named bootstrap stdio forward"))?;
        if actual.to_token_stream().to_string() != operation.canonical_source() {
            return Err(invalid(
                "bootstrap stdio forward changes the qualified tail call or operands",
            ));
        }
        let typed = &signature.typed;
        let file = match operation {
            Operation::Stdin | Operation::Stdout => {
                typed["result"]["result"][0]["struct_impl_hash"].as_str()
            }
            Operation::Read | Operation::WriteAll => {
                crate::structure::receiver_type(&typed["parameters"][0]["type"])
                    .map(|(record, _)| record)
            }
        }
        .ok_or_else(|| invalid("missing bootstrap stdio File prototype"))?;
        let transfer_error = if operation == Operation::WriteAll {
            typed["result"]["result"][1]["struct_impl_hash"]
                .as_str()
                .map(str::to_owned)
        } else {
            None
        };
        let forward = Self {
            operation,
            call,
            file: file.into(),
            transfer_error,
        };
        if crate::function_signature_text(typed)? != forward.checked_signature()? {
            return Err(invalid(
                "bootstrap stdio forward changes the selected Result or borrow prototype",
            ));
        }
        forward.canonical_body()?;
        Ok(forward)
    }

    pub fn canonical_body(&self) -> Result<Value> {
        self.call.validate()?;
        let name = self.operation.interface();
        if self.call.package_slot != "stdlib"
            || self.call.qualified_interface != name
            || self.call.required_contract_hash != self.operation.required()
            || semantic_identity::interface_hash(
                name,
                self.operation.required(),
                &self.call.function_signature_hash,
            )? != self.call.required_interface_hash
        {
            return Err(invalid(
                "invalid bootstrap stdio interface or exact required contract",
            ));
        }
        crate::resolve_function_signature(
            &file_acquisition::manifest(),
            &self.call.function_signature_hash,
            &self.checked_signature()?,
        )?;
        let operands: &[&str] = match self.operation {
            Operation::Stdin | Operation::Stdout => &[],
            Operation::Read => &["exclusive_file", "exclusive_bytes"],
            Operation::WriteAll => &["exclusive_file", "shared_bytes"],
        };
        Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
            "kind": KIND, "call": {"kind":"package_call", "reference":self.call}, "operands":operands,
            "file":{"struct_impl_hash":self.file}, "transfer_error":self.transfer_error,
            "ownership":self.operation.role(), "return":"unchanged_nested_result",
        }}))
    }

    /// Check stdin structural publication; the server separately replays actual owners and native proofs.
    pub(crate) fn check_stdin_archive(
        package: &crate::Package,
        implementation: &str,
        row: &Value,
    ) -> Result<()> {
        let forward = Self::from_body(&row["canonical_body"])?;
        let pinned = package.tables["imports"].values().any(|import| {
            import["library"] == "stdlib"
                && import["type"] == "native_package"
                && import["version"].is_string()
        });
        let entry = package.tables["bindings"].values().any(|binding| {
            binding["impl_hash"] == implementation
                && binding["arch"] == "x86_64"
                && binding["os"] == "linux"
                && binding["interface_hash"]
                    .as_str()
                    .and_then(|id| package.tables["interfaces"].get(id))
                    .is_some_and(|interface| {
                        interface["name"] == "bootstrap_scalar_stdio.stdin"
                            && interface["function_signature_hash"]
                                == forward.call.function_signature_hash
                            && interface["public_contract_hash"] == EMPTY
                    })
        });
        let mut edges = package.tables["verification_obligations"]
            .values()
            .filter(|edge| {
                edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == implementation
            });
        if !pinned
            || !entry
            || !edges
                .next()
                .is_some_and(|edge| edge["caller_required_contract_hash"] == EMPTY)
            || edges.next().is_some()
        {
            return Err(invalid("ordinary bootstrap stdin requires its exact export, import and one stored obligation"));
        }
        Ok(())
    }

    /// Encode stdin's owned-result tail with its own ordinary body kind.
    pub fn stdin_body(&self) -> Result<Value> {
        if self.operation != Operation::Stdin {
            return Err(invalid(
                "ordinary bootstrap stdio forwarding only admits stdin",
            ));
        }
        let mut body = self.canonical_body()?;
        body["body"]["kind"] = json!(STDIN_KIND);
        Ok(body)
    }

    pub fn from_body(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let call: PackageCall = serde_json::from_value(body["call"]["reference"].clone())?;
        let operation = Operation::from_interface(&call.qualified_interface)
            .ok_or_else(|| invalid("unknown bootstrap stdio forward"))?;
        let result = Self {
            operation,
            call,
            file: body["file"]["struct_impl_hash"]
                .as_str()
                .ok_or_else(|| invalid("missing bootstrap stdio File pin"))?
                .into(),
            transfer_error: serde_json::from_value(body["transfer_error"].clone())?,
        };
        let expected = if is_stdin(ast) {
            result.stdin_body()?
        } else {
            result.canonical_body()?
        };
        if expected != *ast {
            return Err(invalid("noncanonical bootstrap stdio forwarding envelope"));
        }
        Ok(result)
    }
}
