//! Canonical Linux File write loop with a single exact local writer.

use super::{DirectCall, LocalCallTarget, AST_ENCODING_VERSION};
use crate::{
    constant::source_constant_pin,
    invalid,
    Result,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, LitStr, Pat, Stmt};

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
    let (record, error) = interface_prototype(signature)?;
    Some((record["struct_impl_hash"].as_str()?, error))
}

/// A caller may retain a named receiver. The write loop itself always uses a pin.
pub(super) fn interface_prototype(signature: &Value) -> Option<(&Value, &str)> {
    let [file, src] = signature["parameters"].as_array()?.as_slice() else {
        return None;
    };
    let borrow = file["type"].as_object()?;
    if borrow.len() != 2 || borrow.get("borrow")? != "exclusive" {
        return None;
    }
    let record = borrow.get("type")?;
    super::ordinary_run_frame::check_record(record).ok()?;
    let [unit, error] = signature["result"]["result"].as_array()?.as_slice() else {
        return None;
    };
    if signature["safety"] != "safe"
        || signature.get("callable_kind").is_some()
        || signature.get("type_parameters").is_some()
        || !crate::structure::identifier(file["name"].as_str()?)
        || !crate::structure::identifier(src["name"].as_str()?)
        || file["name"] == src["name"]
        || src["type"] != "&[U8]"
        || unit != "Unit"
    {
        return None;
    }
    let object = error.as_object()?;
    (object.len() == 1).then_some((record, object.get("struct_impl_hash")?.as_str()?))
}

/// Read the writer selected by the match scrutinee. The full projection
/// still checks all operands and control flow after binding resolution.
pub fn writer_target(source: &str) -> Result<LocalCallTarget> {
    let mut block = syn::parse_str(source).map_err(|_| invalid("invalid named File write_all source"))?;
    let (_, invocation) = loop_site(&mut block)?;
    LocalCallTarget::from_call(invocation, 2)
        .map_err(|_| invalid("File write_all requires a qualified or pinned writer"))
}

/// Check the authored qualified call or replay its explicit pinned spelling from storage.
pub fn project_source(
    signature: &Value,
    source: &str,
    writer: Option<(&str, DirectCall)>,
) -> Result<(String, FileWriteAll)> {
    let (file, error) = prototype(signature)
        .ok_or_else(|| invalid("File write_all requires its exact prototype"))?;
    for pin in [file, error] {
        crate::check_hash(pin)?;
    }
    let mut block: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid named File write_all source"))?;
    let (cause, invocation) = loop_site(&mut block)?;
    let error_type = format_ident!("Record_{}", error);
    let cause_type = format_ident!("Constant_{}", cause);
    let (writer, name) = match writer {
        Some((owner, writer)) => (writer, Some(owner)),
        None => (direct_writer(invocation)?, None),
    };
    writer.validate()?;
    let implementation = LitStr::new(&writer.impl_hash, proc_macro2::Span::call_site());
    let contract = LitStr::new(
        &writer.required_contract_hash,
        proc_macro2::Span::call_site(),
    );
    // Qualifying a writer does not change the operands. Pin only the exact
    // selected path, leaving the author's argument expressions in place.
    // A submitted direct call must already carry both of the selected pins.
    if let Some(name) = name.filter(|_| invocation.args.len() == 2) {
        let path: syn::Path = syn::parse_str(&name.replace('.', "::"))
            .map_err(|_| invalid("invalid qualified local writer"))?;
        if invocation.func.to_token_stream().to_string() != path.to_token_stream().to_string() {
            return Err(invalid("File write_all changed its qualified writer"));
        }
        *invocation.func = parse_quote!(call);
        invocation.args.insert(0, parse_quote!(#contract));
        invocation.args.insert(0, parse_quote!(#implementation));
    }
    let direct = parse_quote!(call(#implementation, #contract, file, &src[transferred as USize..]));
    let named = super::lexical::matched_parameters(
        &block,
        loop_body(direct, &error_type, &cause_type),
        signature,
        &["file", "src"],
    )
    .ok_or_else(|| {
        invalid(
            "File write_all changed its writer, shared suffix, progress update or error branches",
        )
    })?;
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
fn loop_site(block: &mut Block) -> Result<(String, &mut syn::ExprCall)> {
    let fail = || invalid("File write_all requires its single loop and Interrupted arm");
    let [_, _, Stmt::Expr(Expr::While(loop_), _), _] = block.stmts.as_mut_slice() else {
        return Err(fail());
    };
    let [Stmt::Expr(Expr::Match(branches), _)] = loop_.body.stmts.as_mut_slice() else {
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
    let Expr::Call(call) = branches.expr.as_mut() else {
        return Err(fail());
    };
    Ok((cause.into(), call))
}

/// Read the immutable implementation and contract pins from the stored call.
fn direct_writer(call: &syn::ExprCall) -> Result<DirectCall> {
    match LocalCallTarget::from_call(call, 2)? {
        LocalCallTarget::Pinned(reference) => Ok(reference),
        LocalCallTarget::Interface(_) => Err(invalid("named File write_all requires a pinned writer")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_loop_accepts_only_the_resolved_local_writer() -> Result<()> {
        let file = "ac".repeat(32);
        let error = "bc".repeat(32);
        let cause = "cc".repeat(32);
        let signature = json!({
            "safety":"safe", "parameters":[
                {"name":"file","type":{"borrow":"exclusive","type":{"struct_impl_hash":file}}},
                {"name":"src","type":"&[U8]"}
            ], "result":{"result":["Unit",{"struct_impl_hash":error}]}
        });
        let writer = DirectCall {
            impl_hash: "ab".repeat(32),
            required_contract_hash: "cd".repeat(32),
        };
        let call = parse_quote!(lab::channels::send(file, &src[transferred as USize..]));
        let source = loop_body(
            call,
            &format_ident!("Record_{}", error),
            &format_ident!("Constant_{}", cause),
        )
        .to_token_stream()
        .to_string();
        let project =
            |text: &str| project_source(&signature, text, Some(("lab.channels.send", writer.clone())));
        let (named, operation) = project(&source)?;
        assert_eq!(writer_target(&source)?, LocalCallTarget::Interface("lab.channels.send".into()));
        assert_eq!(writer_target(&named)?, LocalCallTarget::Pinned(writer.clone()));
        assert!(writer_target(&named.replace("call (", "other (")).is_err());
        assert_eq!(operation.writer, writer);
        assert_eq!(operation.file, file);
        assert_eq!(project_source(&signature, &named, None)?.1, operation);
        assert_eq!(project(&named)?.1, operation);
        assert!(project(&source.replace("channels", "other")).is_err());
        assert!(project(&named.replace(&writer.impl_hash, &"af".repeat(32))).is_err());
        assert!(project(&named.replace(&writer.required_contract_hash, &"fe".repeat(32))).is_err());

        let mut renamed = signature.clone();
        renamed["parameters"][0]["name"] = json!("handle");
        renamed["parameters"][1]["name"] = json!("bytes");
        let rename = |text: &str| {
            text.replace("file", "handle")
                .replace("src", "bytes")
                .replace("length", "limit")
                .replace("count", "step")
                .replace("cause", "reason")
                .replace("transferred", "cursor")
                .replace("reason , cursor", "cause : reason , transferred : cursor")
        };
        let (stored, recovered) =
            project_source(&renamed, &rename(&source), Some(("lab.channels.send", writer)))?;
        assert_eq!(recovered, operation);
        assert_eq!(stored, rename(&named));
        assert_eq!(project_source(&renamed, &stored, None)?.1, operation);
        assert!(project_source(&signature, &stored, None).is_err());
        // Deferred ownership is a public requirement only. Even an otherwise
        // identical named loop cannot execute against an unresolved receiver.
        let mut public = renamed.clone();
        let owner = json!({"structure_name":"lab.Channel"});
        public["parameters"][0]["type"]["type"] = owner.clone();
        assert_eq!(interface_prototype(&public), Some((&owner, error.as_str())));
        assert!(project_source(&public, &stored, None).is_err());
        public["parameters"][0]["type"]["borrow"] = json!("shared");
        assert!(interface_prototype(&public).is_none());
        for changed in [
            stored.replace("step", "cursor"),
            stored.replace("cursor as", "limit as"),
            stored.replace("cause : reason , transferred : cursor", "reason , cursor"),
        ] {
            assert_ne!(changed, stored);
            assert!(project_source(&renamed, &changed, None).is_err());
        }
        Ok(())
    }
}
