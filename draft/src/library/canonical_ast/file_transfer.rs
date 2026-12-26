//! Canonical projection of Linux File transfers, including its ordered errno mapping.

use super::{PackageCall, AST_ENCODING_VERSION};
use crate::{
    constant::source_constant_pin,
    invalid,
    structure::{receiver_type, ReceiverMode},
    Result,
};
use quote::{format_ident, ToTokens};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, ExprMatch, Ident, Lit, Pat, Stmt};

/// One ordered errno arm. Values and variants remain part of the body identity.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ErrnoArm {
    pub values: Vec<i64>,
    pub variant: String,
}

/// Exact nominal types, dependent call and ordered error outcomes of a File transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTransfer {
    pub record_impl_hash: String,
    pub access_constant_hash: String,
    pub outcome_constant_hash: Option<String>,
    pub error_constant_hash: String,
    pub call: PackageCall,
    pub errno: Vec<ErrnoArm>,
    pub otherwise: String,
}

/// The operation fixes the input borrow, Linux ABI and observable exit variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Read,
    Write,
}

impl Mode {
    /// Recognize a stored transfer without accepting arbitrary operation strings.
    pub fn from_body(ast: &Value) -> Option<Self> {
        match ast["body"]["kind"].as_str()? {
            "file_read" => Some(Self::Read),
            "file_write" => Some(Self::Write),
            _ => None,
        }
    }

    /// Identify the operation from the supported borrowed File prototype.
    pub fn from_signature(signature: &Value) -> Option<Self> {
        prototype(signature).map(|(_, outcome, _)| {
            if outcome.is_some() {
                Self::Read
            } else {
                Self::Write
            }
        })
    }

    /// The fixed canonical operation tag.
    pub fn kind(self) -> &'static str {
        match self {
            Self::Read => "file_read",
            Self::Write => "file_write",
        }
    }

    /// The syscall export selected by the ordinary package walk.
    pub fn syscall(self) -> &'static str {
        match self {
            Self::Read => "syscalls.read",
            Self::Write => "syscalls.write",
        }
    }

    /// The only public stdlib binding permitted for this operation.
    pub fn interface(self) -> &'static str {
        match self {
            Self::Read => "stdlib.io.read",
            Self::Write => "stdlib.io.write",
        }
    }
}

impl FileTransfer {
    /// Recover the operation selected by the typed successful result.
    pub fn mode(&self) -> Mode {
        if self.outcome_constant_hash.is_some() {
            Mode::Read
        } else {
            Mode::Write
        }
    }
    /// Require the Linux binding and exactly one call obligation in a published package.
    pub(crate) fn check_archive(
        &self,
        package: &crate::Package,
        implementation: &str,
        function: &Value,
    ) -> Result<()> {
        let pinned = package.tables["imports"].values().any(|row| {
            row["library"] == self.call.package_slot
                && row["type"] == "native_package"
                && row["version"].is_string()
        });
        let bound = package.tables["bindings"].values().any(|row| {
            row["impl_hash"] == implementation
                && row["arch"] == "x86_64"
                && row["os"] == "linux"
                && row["interface_hash"]
                    .as_str()
                    .and_then(|pin| package.tables["interfaces"].get(pin))
                    .is_some_and(|interface| {
                        interface["name"] == self.mode().interface()
                            && interface["public_contract_hash"] == function["provided_contract_hash"]
                    })
        });
        let mut edges = package.tables["verification_obligations"]
            .values()
            .filter(|row| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation);
        if !pinned
            || !bound
            || !edges
                .next()
                .is_some_and(|row| row["caller_required_contract_hash"] == self.call.required_contract_hash)
            || edges.next().is_some()
        {
            return Err(invalid("File transfer archive requires its exact Linux binding, pinned syscall import and one call obligation"));
        }
        Ok(())
    }
    /// Encode the fixed branch order and exact dependent operands of the typed read.
    pub fn canonical_body(&self) -> Result<Value> {
        for pin in [
            &self.record_impl_hash,
            &self.access_constant_hash,
            &self.error_constant_hash,
        ] {
            crate::check_hash(pin)?;
        }
        if let Some(outcome) = &self.outcome_constant_hash {
            crate::check_hash(outcome)?;
        }
        self.call.validate()?;
        let mode = self.mode();
        let name = mode.syscall();
        if self.call.package_slot != "syscalls"
            || self.call.qualified_interface != name
            || self.call.required_interface_hash
                != crate::semantic_identity::interface_hash(
                    name,
                    &self.call.required_contract_hash,
                    &self.call.function_signature_hash,
                )?
            || self
                .errno
                .iter()
                .any(|arm| arm.values.is_empty() || !variant_name(&arm.variant))
            || !variant_name(&self.otherwise)
        {
            return Err(invalid(
                "File transfer requires the exact syscall interface and unit errno variants",
            ));
        }
        let (operation, prototype, borrow, exits) = match mode {
            Mode::Read => (
                "read",
                "(fd: U32, buf: WriteBuffer<count>, count: USize) -> I64",
                "exclusive_parameter",
                ["empty_request", "invalid_access", "errno", "eof", "bytes"],
            ),
            Mode::Write => (
                "write",
                "(fd: U32, buf: ReadBuffer<count>, count: USize) -> I64",
                "shared_parameter",
                ["empty_request", "invalid_access", "errno", "write_zero", "bytes"],
            ),
        };
        crate::resolve_function_signature(
            &super::file_acquisition::manifest(),
            &self.call.function_signature_hash,
            prototype,
        )?;
        let mut body = json!({
            "kind": mode.kind(), "record": {"struct_impl_hash": self.record_impl_hash},
            "access": {"constant_hash": self.access_constant_hash}, "error": {"constant_hash": self.error_constant_hash},
            (operation): {"kind": "package_call", "reference": self.call},
            "operands": [{"descriptor_parameter": 0}, {(borrow): 1}, {"length_parameter": 1}],
            "exits": exits, "errno": self.errno, "otherwise": self.otherwise,
        });
        if let Some(outcome) = &self.outcome_constant_hash {
            body["outcome"] = json!({"constant_hash": outcome});
        }
        Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": body}))
    }

    /// Decode the typed body and reject fields that disagree with its canonical read semantics.
    pub fn from_body(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let mode = Mode::from_body(ast).ok_or_else(|| invalid("missing File transfer operation"))?;
        let text = |value: &Value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid("missing File read field"))
        };
        let operation = Self {
            record_impl_hash: text(&body["record"]["struct_impl_hash"])?,
            access_constant_hash: text(&body["access"]["constant_hash"])?,
            outcome_constant_hash: (mode == Mode::Read)
                .then(|| text(&body["outcome"]["constant_hash"]))
                .transpose()?,
            error_constant_hash: text(&body["error"]["constant_hash"])?,
            call: serde_json::from_value(
                body[if mode == Mode::Read { "read" } else { "write" }]["reference"].clone(),
            )?,
            errno: serde_json::from_value(body["errno"].clone())?,
            otherwise: text(&body["otherwise"])?,
        };
        if operation.canonical_body()? != *ast {
            return Err(invalid("noncanonical File transfer body"));
        }
        Ok(operation)
    }
}

/// Recover the exact File and error types and distinguish shared writes from exclusive reads.
pub(crate) fn prototype(signature: &Value) -> Option<(&str, Option<&str>, &str)> {
    let [file, buffer] = signature["parameters"].as_array()?.as_slice() else {
        return None;
    };
    let (record, ReceiverMode::Exclusive) = receiver_type(&file["type"])? else {
        return None;
    };
    let [outcome, error] = signature["result"]["result"].as_array()?.as_slice() else {
        return None;
    };
    if signature["safety"] != "safe"
        || signature.get("callable_kind").is_some()
        || signature.get("type_parameters").is_some()
        || file["name"] != "file"
    {
        return None;
    }
    let success = match (buffer["name"].as_str()?, buffer["type"].as_str()?) {
        ("dst", "&mut [U8]") => Some(outcome["constant_hash"].as_str()?),
        ("src", "&[U8]") if outcome == "U64" => None,
        _ => return None,
    };
    Some((record, success, error["constant_hash"].as_str()?))
}

/// Read an identifier from an ordinary local declaration.
fn local_name(statement: &Stmt) -> Option<Ident> {
    let Stmt::Local(local) = statement else {
        return None;
    };
    let Pat::Ident(pattern) = &local.pat else {
        return None;
    };
    Some(pattern.ident.clone())
}

/// Recognize a plain variant identifier without permitting any extra source tokens.
fn variant_name(name: &str) -> bool {
    syn::parse_str::<Ident>(name).is_ok_and(|ident| ident == name && !name.starts_with("r#"))
}

/// Decode a side-effect-free mapping while retaining the order of its arms.
fn errno_mapping(mapping: &ExprMatch, result: &Ident, error: &Ident) -> Option<(Vec<ErrnoArm>, String)> {
    let Expr::Path(selector) = mapping.expr.as_ref() else {
        return None;
    };
    if !mapping.attrs.is_empty()
        || !selector.attrs.is_empty()
        || selector.qself.is_some()
        || !selector.path.is_ident(result)
    {
        return None;
    }
    let (fallback, groups) = mapping.arms.split_last()?;
    let variant = |arm: &syn::Arm| -> Option<String> {
        if !arm.attrs.is_empty() || arm.guard.is_some() {
            return None;
        }
        let Expr::Path(path) = arm.body.as_ref() else {
            return None;
        };
        let mut parts = path.path.segments.iter();
        let first = parts.next()?;
        let variant = parts.next()?;
        (path.attrs.is_empty()
            && path.qself.is_none()
            && path.path.leading_colon.is_none()
            && first.ident == *error
            && first.arguments.is_empty()
            && variant.arguments.is_empty()
            && parts.next().is_none())
        .then(|| variant.ident.to_string())
    };
    let literal = |pattern: &Pat| -> Option<i64> {
        let Pat::Lit(literal) = pattern else { return None };
        let Lit::Int(value) = &literal.lit else {
            return None;
        };
        if !literal.attrs.is_empty() || !matches!(value.suffix(), "" | "i64") {
            return None;
        }
        value.base10_parse().ok()
    };
    let mut errno = Vec::new();
    for arm in groups {
        let values = match &arm.pat {
            Pat::Or(group) if group.attrs.is_empty() && group.leading_vert.is_none() => {
                group.cases.iter().map(&literal).collect::<Option<Vec<_>>>()?
            }
            pattern => vec![literal(pattern)?],
        };
        errno.push(ErrnoArm {
            values,
            variant: variant(arm)?,
        });
    }
    let Pat::Wild(wildcard) = &fallback.pat else {
        return None;
    };
    wildcard.attrs.is_empty().then_some((errno, variant(fallback)?))
}

/// Rebuild the typed transfer from its exact source scaffold and named locals.
pub fn project_source(signature: &Value, source: &str, call: PackageCall) -> Result<(String, FileTransfer)> {
    let (record, outcome, error) =
        prototype(signature).ok_or_else(|| invalid("File transfer requires its exact prototype"))?;
    for pin in [Some(record), outcome, Some(error)].into_iter().flatten() {
        crate::check_hash(pin)?;
    }
    let mut body: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid named File transfer source"))?;
    let text = body.to_token_stream().to_string();
    let (count, result, access, errno, otherwise) = transfer_parts(&mut body, error)?;
    let error_name = format_ident!("Constant_{}", error);
    let access_name = format_ident!("Constant_{}", access);
    let expected: Block = if let Some(outcome) = outcome {
        let outcome_name = format_ident!("Constant_{}", outcome);
        parse_quote!({
            let #count = slice::len(dst);
            if #count == 0 { return Ok(#outcome_name::EmptyRequest); }
            if file.access == #access_name::WriteOnly { return Err(#error_name::InvalidAccess); }
            let #result = unsafe { syscalls::read(resource::get(file) as U32, dst, #count) } as I64;
            if #result < 0i64 { return Err(errno_mapping); }
            if #result == 0i64 { return Ok(#outcome_name::Eof); }
            Ok(#outcome_name::Bytes(#result as U64))
        })
    } else {
        parse_quote!({
            let #count = slice::len(src);
            if #count == 0 { return Ok(0u64); }
            if file.access == #access_name::ReadOnly { return Err(#error_name::InvalidAccess); }
            let #result = unsafe { syscalls::write(resource::get(file) as U32, src, #count) } as I64;
            if #result < 0i64 { return Err(errno_mapping); }
            if #result == 0i64 { return Err(#error_name::WriteZero); }
            Ok(#result as U64)
        })
    };
    if body.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid(
            "named File transfer changed its dependent operands or exit branches",
        ));
    }
    Ok((
        text,
        FileTransfer {
            record_impl_hash: record.into(),
            access_constant_hash: access,
            outcome_constant_hash: outcome.map(str::to_owned),
            error_constant_hash: error.into(),
            call,
            errno,
            otherwise,
        },
    ))
}

/// Extract the local names, access pin and error mapping before comparing all other tokens.
fn transfer_parts(body: &mut Block, error: &str) -> Result<(Ident, Ident, String, Vec<ErrnoArm>, String)> {
    let fail =
        || invalid("named File transfer requires the exact access guard, local bindings and errno match");
    let [count, _, access, read, negative, _, _] = body.stmts.as_mut_slice() else {
        return Err(fail());
    };
    let (Some(count), Some(result)) = (local_name(count), local_name(read)) else {
        return Err(fail());
    };
    if count == result
        || [&count, &result].iter().any(|name| {
            matches!(
                name.to_string().as_str(),
                "file" | "dst" | "src" | "errno_mapping"
            )
        })
    {
        return Err(fail());
    }
    let Stmt::Expr(Expr::If(access), _) = access else {
        return Err(fail());
    };
    let Expr::Binary(test) = access.cond.as_ref() else {
        return Err(fail());
    };
    let Expr::Path(mode) = test.right.as_ref() else {
        return Err(fail());
    };
    let access = mode
        .path
        .segments
        .first()
        .and_then(|part| source_constant_pin(&part.ident.to_string()).map(str::to_owned))
        .ok_or_else(fail)?;
    let Stmt::Expr(Expr::If(negative), _) = negative else {
        return Err(fail());
    };
    let [Stmt::Expr(Expr::Return(ret), _)] = negative.then_branch.stmts.as_mut_slice() else {
        return Err(fail());
    };
    let Some(Expr::Call(err)) = ret.expr.as_deref_mut() else {
        return Err(fail());
    };
    let Some(argument) = err.args.first_mut() else {
        return Err(fail());
    };
    let Expr::Match(mapping) = argument else {
        return Err(fail());
    };
    let (errno, otherwise) =
        errno_mapping(mapping, &result, &format_ident!("Constant_{}", error)).ok_or_else(fail)?;
    *argument = parse_quote!(errno_mapping);
    Ok((count, result, access, errno, otherwise))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        canonical_ast::{decode_body, encode_body},
        named_function_text::NamedFunctionText,
        semantic_identity::{interface_hash, SemanticFunction},
    };

    /// Round-trip the shipped read and verify that identity binds operands, error mapping and pins.
    #[test]
    fn file_read_wire_restores_source_without_an_ast_field() {
        let manifest = super::super::file_acquisition::manifest();
        let mut package = crate::Package::empty(manifest.clone());
        let prototype = crate::parse_function_signature(
            &manifest,
            "(fd: U32, buf: WriteBuffer<count>, count: USize) -> I64",
        )
        .unwrap();
        let prototype = package.stage_function_signature(&prototype.typed).unwrap();
        let contract = "ab".repeat(32);
        let name = "syscalls.read";
        let reference = PackageCall {
            package_slot: "syscalls".into(),
            qualified_interface: name.into(),
            required_interface_hash: interface_hash(name, &contract, &prototype).unwrap(),
            required_contract_hash: contract.clone(),
            function_signature_hash: prototype,
        };
        let functions: Vec<Value> =
            serde_json::from_str(include_str!("../../../packages/stdlib/functions.json")).unwrap();
        let read = functions
            .iter()
            .find(|row| row["implHash"] == "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc")
            .unwrap();
        let source = read["canonicalBody"].as_str().unwrap();
        let signatures: Vec<Value> =
            serde_json::from_str(include_str!("../../../packages/stdlib/function_signatures.json")).unwrap();
        let prototype = signatures
            .iter()
            .find(|row| row["functionSignatureHash"] == read["functionSignatureHash"])
            .unwrap();
        let signature = crate::parse_function_signature(
            &manifest,
            prototype["functionSignatureContent"].as_str().unwrap(),
        )
        .unwrap();
        let (named, ast) =
            NamedFunctionText::from_file_transfer(source, &signature, reference.clone()).unwrap();
        let (renamed, renamed_body) = NamedFunctionText::from_file_transfer(
            &source.replace("count", "extent").replace("result", "returned"),
            &signature,
            reference.clone(),
        )
        .unwrap();
        assert_ne!(renamed.text, named.text);
        assert_eq!(renamed_body, ast);
        let read = FileTransfer::from_body(&ast).unwrap();
        assert_eq!(
            read.errno[0],
            ErrnoArm {
                values: vec![-1, -13, -30],
                variant: "PermissionDenied".into()
            }
        );
        assert_eq!(read.otherwise, "Other");
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);

        let signature_pin = package.stage_function_signature(&signature.typed).unwrap();
        let mut function =
            SemanticFunction::new(&signature_pin, ast.clone(), &contract, "x86_64", "linux").unwrap();
        function.named_text = Some(named);
        let row = serde_json::to_value(&function).unwrap();
        let wire = crate::record::encode_unified_function_row(&function.impl_hash, &row).unwrap();
        assert_eq!(
            crate::record::decode_unified_function_row(&wire).unwrap(),
            (function.impl_hash.clone(), row.clone())
        );
        let published = package.as_unified_profile().unwrap();
        let refused = read
            .check_archive(&published, &function.impl_hash, &row)
            .unwrap_err();
        assert!(refused
            .to_string()
            .contains("pinned syscall import and one call obligation"));

        let mut altered = ast.clone();
        altered["body"]["operands"][2]["length_parameter"] = json!(0);
        assert!(encode_body(&altered).is_err());
        let mut altered = ast;
        altered["body"]["errno"][0]["variant"] = json!("Other");
        let mut forged =
            SemanticFunction::new(&signature_pin, altered, &contract, "x86_64", "linux").unwrap();
        forged.named_text = function.named_text.clone();
        assert!(forged.validate().is_err());
        let wrong = source.replace("as U32 , dst , count", "as U32 , dst , 0");
        assert_ne!(wrong, source);
        assert!(NamedFunctionText::from_file_transfer(&wrong, &signature, reference).is_err());
    }
}
