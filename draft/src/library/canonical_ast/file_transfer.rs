//! Canonical projection of Linux File transfers, including its ordered errno mapping.

use super::{scoped_syscall::DescriptorUse, BorrowRole, PackageCall, AST_ENCODING_VERSION};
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

/// The fields carrying a propagated error and cumulative progress.
/// Both exit paths must bind the same projections of the declared type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferFields {
    pub error: String,
    pub progress: String,
}

impl TransferFields {
    /// ADR-060 public names, also implicit in the original wire format.
    pub fn published() -> Self {
        Self { error: "cause".into(), progress: "transferred".into() }
    }

    pub fn decode(body: &Value) -> Result<Self> {
        let fields = match body.get("transfer_fields") {
            Some(value) => serde_json::from_value(value.clone())?,
            None => Self::published(),
        };
        fields.validate()?;
        Ok(fields)
    }

    pub(super) fn validate(&self) -> Result<()> {
        if self.error == self.progress || super::binding_ident(&self.error).is_none()
            || super::binding_ident(&self.progress).is_none()
        {
            return Err(invalid("expected distinct transfer result fields"));
        }
        Ok(())
    }

    /// Layout follows declaration order. The roles follow the values, so a
    /// reordered declaration still has to match the exact nominal error type.
    pub fn matches(&self, record: &crate::structure::Declaration, error: &str) -> bool {
        use crate::structure::MemberType;
        record.fields.len() == 2 && self.validate().is_ok()
            && record.fields.iter().any(|f| f.name == self.error
                && matches!(&f.kind, MemberType::Constant { constant_hash } if constant_hash == error))
            && record.fields.iter().any(|f| f.name == self.progress
                && matches!(&f.kind, MemberType::Scalar(kind) if kind == "U64"))
    }
}

/// The published ADR-060 interface uses this exact one-rule contract.
/// Detached callers of that interface still need its original identity.
pub fn read_prefix() -> &'static str {
    static PIN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    PIN.get_or_init(|| crate::semantic_identity::ensures_contract("read_writes_prefix(dst)"))
}

/// Parse the rule independently of any declaration. Admission must also
/// bind its single operand to the mutable buffer of the resolved reader.
pub fn prefix_operand(predicate: &str) -> Option<&str> {
    let name = predicate.strip_prefix("read_writes_prefix(")?.strip_suffix(')')?;
    super::binding_ident(name)?;
    Some(name)
}

/// Instantiate the postcondition from the checked receiver and buffer slots.
pub fn read_predicate(signature: &Value) -> Option<String> {
    if Mode::from_signature(signature)? != Mode::Read {
        return None;
    }
    prefix_for(signature["parameters"][1]["name"].as_str()?)
}

pub(super) fn prefix_for(name: &str) -> Option<String> {
    super::binding_ident(name)?;
    Some(format!("read_writes_prefix({name})"))
}

#[test]
fn read_prefix_preserves_the_one_rule_contract_identity() {
    assert_eq!(read_prefix(), "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907");
    assert_ne!(read_prefix(), crate::semantic_identity::ensures_contract("read_writes_prefix(src)"));
}

#[test]
fn prefix_operand_tracks_the_exclusive_buffer_and_preserves_exact_pins() {
    let mut signature = json!({"safety":"safe","parameters":[
        {"name":"stream","type":{"borrow":"exclusive","type":{"struct_impl_hash":"1".repeat(64)}}},
        {"name":"dst","type":"&mut [U8]"}],
        "result":{"result":[{"constant_hash":"2".repeat(64)},{"constant_hash":"3".repeat(64)}]}});
    let original = read_predicate(&signature).unwrap();
    assert_eq!(crate::semantic_identity::ensures_contract(&original), read_prefix());
    signature["parameters"][1]["name"] = json!("output_bytes");
    let renamed = read_predicate(&signature).unwrap();
    assert_eq!(prefix_operand(&renamed), Some("output_bytes"));
    assert_ne!(crate::semantic_identity::ensures_contract(&renamed), read_prefix());
    for bad in ["read_writes_prefix()", "read_writes_prefix(a, b)", "read_writes_prefix(dst[0])",
                "read_writes_prefix( dst )", "read_writes_prefix(dst) trailing"] {
        assert_eq!(prefix_operand(bad), None);
    }
    signature["parameters"][1]["type"] = json!("&[U8]");
    assert_eq!(read_predicate(&signature), None);
    signature["parameters"][1]["type"] = json!("&mut [U8]");
    signature["parameters"][1]["name"] = json!("stream");
    assert_eq!(read_predicate(&signature), None);
}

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

    /// Compare the entire control flow, including the binding of each local use.
    /// The read prefix checker supplies its own expected block and exact pins.
    pub fn matches_bound_block(self, signature: &Value, actual: &Block, expected: Block) -> bool {
        let buffer = match self {
            Self::Read => "dst",
            Self::Write => "src",
        };
        Self::from_signature(signature) == Some(self)
            && super::lexical::matched_parameters(actual, expected, signature, &["file", buffer])
                .is_some()
    }

    /// The fixed canonical operation tag.
    pub fn kind(self) -> &'static str {
        match self {
            Self::Read => "file_read",
            Self::Write => "file_write",
        }
    }

    /// The provider writes into the destination or borrows the source for reading.
    pub fn descriptor_use(self) -> DescriptorUse {
        DescriptorUse::transfer(match self {
            Self::Read => BorrowRole::Exclusive,
            Self::Write => BorrowRole::Shared,
        })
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
        self.mode().descriptor_use().check_signature(package, &self.call.function_signature_hash)?;
        if self.mode() == Mode::Read {
            let signature = package.function_signature(function)?;
            let predicate = read_predicate(&signature.typed)
                .ok_or_else(|| invalid("missing File read destination"))?;
            if function["provided_contract_hash"] != crate::semantic_identity::ensures_contract(&predicate) {
                return Err(invalid("File read contract does not bind its destination"));
            }
        }
        let pinned = package.tables["imports"].values().any(|row| {
            row["library"] == self.call.package_slot
                && row["type"] == "native_package"
                && row["version"].is_string()
        });
        let declaration = &package.tables["structures"]
            .get(&self.record_impl_hash)
            .ok_or_else(|| invalid("missing descriptor declaration"))?["canonical_declaration"];
        let field = declaration["resource"]["field"]
            .as_str()
            .ok_or_else(|| invalid("missing descriptor slot"))?;
        let owner = super::file_close::descriptor_owner(package, &self.record_impl_hash, field)?;
        let bound = package.tables["bindings"].values().any(|row| {
            row["impl_hash"] == implementation
                && row["arch"] == "x86_64"
                && row["os"] == "linux"
                && row["interface_hash"]
                    .as_str()
                    .and_then(|pin| package.tables["interfaces"].get(pin))
                    .is_some_and(|interface| {
                        interface["name"].as_str().is_some_and(|name|
                            crate::unified_imports::slot_prefixes_interface(owner, name).unwrap_or(false))
                            && super::file_release::matches_prototype(package, row, interface, function)
                            && interface["public_contract_hash"]
                                == function["provided_contract_hash"]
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
        let name = &self.call.qualified_interface;
        if !mode.descriptor_use().matches(&self.call)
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
        let (operation, borrow, exits) = match mode {
            Mode::Read => (
                "read",
                "exclusive_parameter",
                ["empty_request", "invalid_access", "errno", "eof", "bytes"],
            ),
            Mode::Write => (
                "write",
                "shared_parameter",
                ["empty_request", "invalid_access", "errno", "write_zero", "bytes"],
            ),
        };
        mode.descriptor_use().check_detached(&self.call)?;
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
        || file["name"] == buffer["name"]
        || !crate::structure::identifier(file["name"].as_str()?)
        || !crate::structure::identifier(buffer["name"].as_str()?)
    {
        return None;
    }
    let success = match buffer["type"].as_str()? {
        "&mut [U8]" => Some(outcome["constant_hash"].as_str()?),
        "&[U8]" if outcome == "U64" => None,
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
pub(super) fn errno_mapping(mapping: &ExprMatch, result: &Ident, error: &Ident) -> Option<(Vec<ErrnoArm>, String)> {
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
    let (access, errno, otherwise) = transfer_parts(&mut body, error)?;
    let error_name = format_ident!("Constant_{}", error);
    let access_name = format_ident!("Constant_{}", access);
    let mode = if outcome.is_some() { Mode::Read } else { Mode::Write };
    let transfer = crate::linux_review::path(mode.descriptor_use().call_role(&call)?)?;
    let expected: Block = if let Some(outcome) = outcome {
        let outcome_name = format_ident!("Constant_{}", outcome);
        parse_quote!({
            let count = slice::len(dst);
            if count == 0 { return Ok(#outcome_name::EmptyRequest); }
            if file.access == #access_name::WriteOnly { return Err(#error_name::InvalidAccess); }
            let result = unsafe { #transfer(resource::get(file) as U32, dst, count) } as I64;
            if result < 0i64 { return Err(match result {}); }
            if result == 0i64 { return Ok(#outcome_name::Eof); }
            Ok(#outcome_name::Bytes(result as U64))
        })
    } else {
        parse_quote!({
            let count = slice::len(src);
            if count == 0 { return Ok(0u64); }
            if file.access == #access_name::ReadOnly { return Err(#error_name::InvalidAccess); }
            let result = unsafe { #transfer(resource::get(file) as U32, src, count) } as I64;
            if result < 0i64 { return Err(match result {}); }
            if result == 0i64 { return Err(#error_name::WriteZero); }
            Ok(result as U64)
        })
    };
    if !mode.matches_bound_block(signature, &body, expected) {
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

/// Retain the actual match selector so the lexical comparison can check its binding.
fn transfer_parts(body: &mut Block, error: &str) -> Result<(String, Vec<ErrnoArm>, String)> {
    let fail =
        || invalid("named File transfer requires the exact access guard, local bindings and errno match");
    let [_, _, access, read, negative, _, _] = body.stmts.as_mut_slice() else {
        return Err(fail());
    };
    let result = local_name(read).ok_or_else(fail)?;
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
    mapping.arms.clear();
    Ok((access, errno, otherwise))
}
