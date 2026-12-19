//! Canonical projection of the Linux File read, including its ordered errno mapping.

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

/// Exact nominal types, dependent call and error outcomes of the File read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRead {
    pub record_impl_hash: String,
    pub access_constant_hash: String,
    pub outcome_constant_hash: String,
    pub error_constant_hash: String,
    pub read: PackageCall,
    pub errno: Vec<ErrnoArm>,
    pub otherwise: String,
}

impl FileRead {
    /// Require the Linux binding and exactly one call obligation in a published package.
    pub(crate) fn check_archive(&self, package: &crate::Package, implementation: &str, function: &Value) -> Result<()> {
        let pinned = package.tables["imports"].values().any(|row| {
            row["library"] == self.read.package_slot && row["type"] == "native_package" && row["version"].is_string()
        });
        let bound = package.tables["bindings"].values().any(|row| {
            row["impl_hash"] == implementation && row["arch"] == "x86_64" && row["os"] == "linux"
                && row["interface_hash"].as_str().and_then(|pin| package.tables["interfaces"].get(pin))
                    .is_some_and(|interface| interface["name"] == "stdlib.io.read"
                        && interface["public_contract_hash"] == function["provided_contract_hash"])
        });
        let mut edges = package.tables["verification_obligations"].values().filter(|row| {
            row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation
        });
        if !pinned || !bound || !edges.next().is_some_and(|row| {
            row["caller_required_contract_hash"] == self.read.required_contract_hash
        }) || edges.next().is_some() {
            return Err(invalid("File read archive requires its exact Linux binding, pinned syscall import and one call obligation"));
        }
        Ok(())
    }
    /// Encode the fixed branch order and exact dependent operands of the typed read.
    pub fn canonical_body(&self) -> Result<Value> {
        for pin in [
            &self.record_impl_hash,
            &self.access_constant_hash,
            &self.outcome_constant_hash,
            &self.error_constant_hash,
        ] {
            crate::check_hash(pin)?;
        }
        self.read.validate()?;
        let name = "syscalls.read";
        if self.read.package_slot != "syscalls"
            || self.read.qualified_interface != name
            || self.read.required_interface_hash
                != crate::semantic_identity::interface_hash(
                    name,
                    &self.read.required_contract_hash,
                    &self.read.function_signature_hash,
                )?
            || self
                .errno
                .iter()
                .any(|arm| arm.values.is_empty() || !variant_name(&arm.variant))
            || !variant_name(&self.otherwise)
        {
            return Err(invalid(
                "File read requires the exact read interface and unit errno variants",
            ));
        }
        crate::resolve_function_signature(
            &super::file_acquisition::manifest(),
            &self.read.function_signature_hash,
            "(fd: U32, buf: WriteBuffer<count>, count: USize) -> I64",
        )?;
        Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
            "kind": "file_read", "record": {"struct_impl_hash": self.record_impl_hash},
            "access": {"constant_hash": self.access_constant_hash},
            "outcome": {"constant_hash": self.outcome_constant_hash}, "error": {"constant_hash": self.error_constant_hash},
            "read": {"kind": "package_call", "reference": self.read},
            "operands": [{"descriptor_parameter": 0}, {"exclusive_parameter": 1}, {"length_parameter": 1}],
            "exits": ["empty_request", "invalid_access", "errno", "eof", "bytes"],
            "errno": self.errno, "otherwise": self.otherwise,
        }}))
    }

    /// Decode the typed body and reject fields that disagree with its canonical read semantics.
    pub fn from_body(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let text = |value: &Value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid("missing File read field"))
        };
        let operation = Self {
            record_impl_hash: text(&body["record"]["struct_impl_hash"])?,
            access_constant_hash: text(&body["access"]["constant_hash"])?,
            outcome_constant_hash: text(&body["outcome"]["constant_hash"])?,
            error_constant_hash: text(&body["error"]["constant_hash"])?,
            read: serde_json::from_value(body["read"]["reference"].clone())?,
            errno: serde_json::from_value(body["errno"].clone())?,
            otherwise: text(&body["otherwise"])?,
        };
        if operation.canonical_body()? != *ast {
            return Err(invalid("noncanonical File read body"));
        }
        Ok(operation)
    }
}

/// Require the exact read prototype when distinguishing a named File read from ordinary ABI calls.
pub(crate) fn prototype(signature: &Value) -> Option<(&str, &str, &str)> {
    let [file, dst] = signature["parameters"].as_array()?.as_slice() else {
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
        || dst["name"] != "dst"
        || dst["type"] != "&mut [U8]"
    {
        return None;
    }
    Some((
        record,
        outcome["constant_hash"].as_str()?,
        error["constant_hash"].as_str()?,
    ))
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

/// Rebuild the typed read from the exact source scaffold and named local bindings.
pub fn project_source(signature: &Value, source: &str, read: PackageCall) -> Result<(String, FileRead)> {
    let (record, outcome, error) =
        prototype(signature).ok_or_else(|| invalid("File read requires its exact prototype"))?;
    for pin in [record, outcome, error] {
        crate::check_hash(pin)?;
    }
    let mut body: Block = syn::parse_str(source).map_err(|_| invalid("invalid named File read source"))?;
    let text = body.to_token_stream().to_string();
    let (count, result, access, errno, otherwise) = read_parts(&mut body, error)?;
    let outcome_name = format_ident!("Constant_{}", outcome);
    let error_name = format_ident!("Constant_{}", error);
    let access_name = format_ident!("Constant_{}", access);
    let expected: Block = parse_quote!({
        let #count = slice::len(dst);
        if #count == 0 { return Ok(#outcome_name::EmptyRequest); }
        if file.access == #access_name::WriteOnly { return Err(#error_name::InvalidAccess); }
        let #result = unsafe { syscalls::read(resource::get(file) as U32, dst, #count) } as I64;
        if #result < 0i64 { return Err(errno_mapping); }
        if #result == 0i64 { return Ok(#outcome_name::Eof); }
        Ok(#outcome_name::Bytes(#result as U64))
    });
    if body.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid(
            "named File read changed its dependent operands or exit branches",
        ));
    }
    Ok((
        text,
        FileRead {
            record_impl_hash: record.into(),
            access_constant_hash: access,
            outcome_constant_hash: outcome.into(),
            error_constant_hash: error.into(),
            read,
            errno,
            otherwise,
        },
    ))
}

/// Extract the local names, access pin and error mapping before comparing all other tokens.
fn read_parts(body: &mut Block, error: &str) -> Result<(Ident, Ident, String, Vec<ErrnoArm>, String)> {
    let fail = || invalid("named File read requires the exact access guard, local bindings and errno match");
    let [count, _, access, read, negative, _, _] = body.stmts.as_mut_slice() else {
        return Err(fail());
    };
    let (Some(count), Some(result)) = (local_name(count), local_name(read)) else {
        return Err(fail());
    };
    if count == result
        || [&count, &result]
            .iter()
            .any(|name| matches!(name.to_string().as_str(), "file" | "dst" | "errno_mapping"))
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
        let (named, ast) = NamedFunctionText::from_file_read(source, &signature, reference.clone()).unwrap();
        let (renamed, renamed_body) = NamedFunctionText::from_file_read(
            &source.replace("count", "extent").replace("result", "returned"),
            &signature,
            reference.clone(),
        )
        .unwrap();
        assert_ne!(renamed.text, named.text);
        assert_eq!(renamed_body, ast);
        let read = FileRead::from_body(&ast).unwrap();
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
        let refused = read.check_archive(&published, &function.impl_hash, &row).unwrap_err();
        assert!(refused.to_string().contains("pinned syscall import and one call obligation"));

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
        assert!(NamedFunctionText::from_file_read(&wrong, &signature, reference).is_err());
    }
}
