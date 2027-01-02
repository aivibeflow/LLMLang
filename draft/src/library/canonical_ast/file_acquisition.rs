//! Canonical source projection for the checked Linux standard-stream acquisition.

use crate::canonical_ast::scoped_syscall::DescriptorUse;
use super::{PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, Manifest, Result, constant::source_constant_pin, structure::{receiver_type, source_record_pin, ReceiverMode}};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, visit_mut::{self, VisitMut}, Block, Expr, ExprCall, Pat, Stmt};

/// Exact source-derived acquisition pins and canonical named token text.
pub struct Source {
    interface: String,
    pub record_impl_hash: String,
    pub error_constant_hash: String,
    pub access_constant_hash: String,
    pub standard_descriptor: u32,
    pub text: String,
}

/// The exact File, variant types and fcntl requirement for ordinary stdio acquisition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileAcquisition {
    pub record_impl_hash: String,
    pub access_constant_hash: String,
    pub error_constant_hash: String,
    pub standard_descriptor: u32,
    pub fcntl: PackageCall,
}

impl Source {
    /// Attach the retained call requirement to the checked source pins.
    pub fn operation(&self, fcntl: PackageCall) -> Result<FileAcquisition> {
        if fcntl.qualified_interface != self.interface {
            return Err(invalid("descriptor command import differs from the acquisition source"));
        }
        Ok(FileAcquisition { record_impl_hash: self.record_impl_hash.clone(), access_constant_hash: self.access_constant_hash.clone(),
            error_constant_hash: self.error_constant_hash.clone(), standard_descriptor: self.standard_descriptor, fcntl })
    }
}

impl FileAcquisition {
    /// Encode the fixed duplicate, flag query and ownership exits with exact nominal pins.
    pub fn canonical_body(&self) -> Result<Value> {
        for pin in [&self.record_impl_hash, &self.access_constant_hash, &self.error_constant_hash] {
            crate::check_hash(pin)?;
        }
        self.fcntl.validate()?;
        let name = &self.fcntl.qualified_interface;
        if self.standard_descriptor > 2 || !DescriptorUse::COMMAND.matches(&self.fcntl)
            || self.fcntl.required_interface_hash != crate::semantic_identity::interface_hash(
                name, &self.fcntl.required_contract_hash, &self.fcntl.function_signature_hash,
            )?
        {
            return Err(invalid("File acquisition requires an exact standard descriptor and fcntl interface"));
        }
        DescriptorUse::COMMAND.check_detached(&self.fcntl)?;
        Ok(json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {
                "kind": "file_acquisition",
                "record": {"struct_impl_hash": self.record_impl_hash},
                "access": {"constant_hash": self.access_constant_hash},
                "error": {"constant_hash": self.error_constant_hash},
                "fcntl": {"kind": "package_call", "reference": self.fcntl},
                "duplicate": {"descriptor": self.standard_descriptor, "command": 1030, "minimum": 3},
                "flags": {"descriptor": "shared_duplicate", "command": 3, "argument": 0},
                "required_access": u32::from(self.standard_descriptor != 0),
                "exits": ["duplicate_errno", "dispose_after_flags_errno", "dispose_after_access_rejection", "return_owner"],
            }
        }))
    }

    /// Parse the canonical acquisition while enforcing all fixed branch and operand fields.
    pub fn from_body(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let text = |value: &Value| value.as_str().map(str::to_owned).ok_or_else(|| invalid("missing File acquisition pin"));
        let descriptor = body["duplicate"]["descriptor"].as_u64().and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| invalid("missing File acquisition descriptor"))?;
        let operation = Self { record_impl_hash: text(&body["record"]["struct_impl_hash"])?,
            access_constant_hash: text(&body["access"]["constant_hash"])?, error_constant_hash: text(&body["error"]["constant_hash"])?,
            standard_descriptor: descriptor, fcntl: serde_json::from_value(body["fcntl"]["reference"].clone())? };
        if operation.canonical_body()? != *ast {
            return Err(invalid("noncanonical File acquisition body"));
        }
        Ok(operation)
    }
}

/// Reconstruct the exact prototype profile for named-text replay.
pub(crate) fn manifest() -> Manifest {
    Manifest { language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(), dependencies: Default::default() }
}

/// Require the exact named Linux profile before admitting an acquisition row.
pub(crate) fn check_admission(manifest: &Manifest, function: &crate::semantic_identity::SemanticFunction) -> Result<()> {
    if function.canonical_body["body"]["kind"] != "file_acquisition" {
        return Ok(());
    }
    if manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux") || function.named_text.is_none()
    {
        return Err(invalid("functions: File acquisition requires exact named Linux x86-64 source"));
    }
    Ok(())
}

/// Require the local archive pins used by the cold acquisition replay.
pub(crate) fn check_archive(package: &crate::Package, implementation: &str, operation: &FileAcquisition) -> Result<()> {
    DescriptorUse::COMMAND.check_signature(package, &operation.fcntl.function_signature_hash)?;
    let pinned = package.tables["imports"].values().any(|row| {
        row["library"] == operation.fcntl.package_slot && row["type"] == "native_package" && row["version"].is_string()
    });
    let bound = package.tables["bindings"].values().any(|row| {
        row["impl_hash"] == implementation && row["arch"] == "x86_64" && row["os"] == "linux"
    });
    let mut edges = package.tables["verification_obligations"].values().filter(|row| {
        row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation
    });
    if !pinned || !bound || !edges.next().is_some_and(|row| {
        row["caller_required_contract_hash"] == operation.fcntl.required_contract_hash
    }) || edges.next().is_some() {
        return Err(invalid("File acquisition archive requires its Linux binding, pinned fcntl import and one call obligation"));
    }
    Ok(())
}

/// Read a plain, unqualified-by-root call path from the authored fragment.
fn call_name(call: &ExprCall) -> Option<String> {
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    (path.qself.is_none() && path.path.leading_colon.is_none())
        .then(|| path.path.segments.iter().map(|segment| segment.ident.to_string()).collect::<Vec<_>>().join("::"))
}

/// Recover the identifier and initializer from a simple local binding.
fn local(statement: &Stmt) -> Option<(&syn::Ident, &Expr)> {
    let Stmt::Local(local) = statement else {
        return None;
    };
    let Pat::Ident(pattern) = &local.pat else {
        return None;
    };
    let init = local.init.as_ref()?;
    (pattern.subpat.is_none() && pattern.by_ref.is_none() && init.diverge.is_none())
        .then_some((&pattern.ident, init.expr.as_ref()))
}

/// Project the exact acquire and flag-query sites and validate every exit expression.
pub fn project_source(signature: &Value, source: &str) -> Result<Source> {
    if signature["safety"] != "safe" || signature.get("callable_kind").is_some()
        || signature.get("type_parameters").is_some()
        || !signature["parameters"].as_array().is_some_and(Vec::is_empty)
        || !signature["result"]["result"].as_array().is_some_and(|types| types.len() == 2)
    {
        return Err(invalid("File stdio requires its exact safe, parameter-free Result prototype"));
    }
    let Some((file, ReceiverMode::Owned)) = receiver_type(&signature["result"]["result"][0]) else {
        return Err(invalid(
            "File stdio requires the exact owned result declaration",
        ));
    };
    let block: Block = syn::parse_str(source).map_err(|_| invalid("invalid named File acquisition text"))?;
    let error_pin = signature["result"]["result"][1]["constant_hash"].as_str()
        .ok_or_else(|| invalid("File stdio requires its exact error type"))?;
    let [acquire, flags, negative, mode, reject, success] = block.stmts.as_slice() else {
        return Err(invalid(
            "File stdio must acquire once and inspect the resulting descriptor",
        ));
    };
    let Some((stream, Expr::Match(selected))) = local(acquire) else {
        return Err(invalid("File stdio must match its owned acquisition"));
    };
    let [success_arm, failure_arm] = selected.arms.as_slice() else {
        return Err(invalid(
            "File stdio requires success and failure acquisition outcomes",
        ));
    };
    let (Pat::TupleStruct(success_pattern), Pat::TupleStruct(failure_pattern)) =
        (&success_arm.pat, &failure_arm.pat)
    else {
        return Err(invalid(
            "File stdio acquisition must select the matching owner or error",
        ));
    };
    let (Some(Pat::Ident(acquired)), Some(Pat::Ident(error))) =
        (success_pattern.elems.first(), failure_pattern.elems.first())
    else {
        return Err(invalid(
            "File stdio acquisition requires named outcome bindings",
        ));
    };
    let (acquired, error) = (&acquired.ident, &error.ident);
    let expected_success: syn::Arm = parse_quote!(Ok(#acquired) => #acquired,);
    let expected_failure: Pat = syn::parse_quote!(Err(#error));
    if success_arm.to_token_stream().to_string() != expected_success.to_token_stream().to_string()
        || failure_arm.pat.to_token_stream().to_string()
            != expected_failure.to_token_stream().to_string()
        || failure_arm.guard.is_some()
        || !failure_arm.attrs.is_empty()
        || !matches!(returned_error(&failure_arm.body), Some(Expr::Match(errors))
            if matches!(errors.expr.as_ref(), Expr::Path(path) if path.path.is_ident(error)))
    {
        return Err(invalid(
            "File stdio acquisition must move the owner and return the acquisition error",
        ));
    }
    let Expr::Call(call) = selected.expr.as_ref() else {
        return Err(invalid(
            "File stdio must acquire its descriptor through the resource boundary",
        ));
    };
    if call_name(call).as_deref() != Some("resource::acquire") {
        return Err(invalid(
            "File stdio must acquire its descriptor through the resource boundary",
        ));
    }
    let (record_arg, raw_arg) = match (call.args.len(), call.args.first(), call.args.last()) {
        (2, Some(Expr::Struct(record)), Some(Expr::Unsafe(raw))) => (record, raw),
        _ => return Err(invalid("resource acquisition requires its exact record and duplicate call")),
    };
    let [Stmt::Expr(Expr::Call(duplicate), None)] = raw_arg.block.stmts.as_slice() else {
        return Err(invalid("resource acquisition requires its exact unsafe syscall"));
    };
    let Expr::Path(path) = duplicate.func.as_ref() else {
        return Err(invalid("missing qualified descriptor command"));
    };
    let interface = super::package_call::qualified_path(path)
        .ok_or_else(|| invalid("invalid descriptor command path"))?;
    let role = DescriptorUse::COMMAND.reviewed_role(&interface)
        .ok_or_else(|| invalid("File stdio requires exact fcntl duplication"))?;
    let fcntl_path = crate::linux_review::path(role)?;
    let mut operands = duplicate.args.iter().map(|operand| match operand {
        Expr::Lit(lit) => match &lit.lit {
            syn::Lit::Int(value) => value.base10_parse::<u32>().ok(),
            _ => None,
        },
        _ => None,
    });
    let (Some(Some(fd @ 0..=2)), Some(Some(1030)), Some(Some(3)), None) =
        (operands.next(), operands.next(), operands.next(), operands.next())
    else {
        return Err(invalid("resource acquisition requires the exact descriptor duplication operands"));
    };
    let access_mode = if fd == 0 { 0_i64 } else { 1_i64 };
    let access = if fd == 0 { "ReadOnly" } else { "WriteOnly" };
    if record_arg.path.get_ident().and_then(|name| source_record_pin(&name.to_string()).map(str::to_owned))
        .as_deref() != Some(file)
    {
        return Err(invalid("File acquisition uses a different record pin from its return type"));
    }
    let Some(field) = record_arg.fields.first().filter(|_| record_arg.fields.len() == 1) else {
        return Err(invalid("File acquisition requires its exact access initializer"));
    };
    let access_pin = match &field.expr {
        Expr::Path(path) if path.qself.is_none() && path.path.leading_colon.is_none()
            && path.path.segments.len() == 2 && path.path.segments.last().is_some_and(|item| item.ident == access)
            && matches!(&field.member, syn::Member::Named(name) if name == "access") =>
                path.path.segments.first().and_then(|item| source_constant_pin(&item.ident.to_string()).map(str::to_owned)),
        _ => None,
    }.ok_or_else(|| invalid("File acquisition access does not match the selected descriptor"))?;
    let Some((flag_name, expression)) = local(flags) else {
        return Err(invalid("File stdio requires a flag result binding"));
    };
    let expected: Expr = parse_quote!(unsafe {
        #fcntl_path(resource::get(&#stream) as U32, 3u32, 0u64)
    } as I64);
    if expression.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid(
            "File stdio requires F_GETFL on a shared loan of the duplicate",
        ));
    }
    let Stmt::Expr(Expr::If(negative), _) = negative else {
        return Err(invalid(
            "File stdio must keep the error path after flag lookup",
        ));
    };
    let negative_test: Expr = parse_quote!(#flag_name < 0i64);
    if negative.cond.to_token_stream().to_string() != negative_test.to_token_stream().to_string()
        || negative.else_branch.is_some()
        || !returns_error(&negative.then_branch)
    {
        return Err(invalid(
            "File stdio must return its flag error with cleanup pending",
        ));
    }
    let Some((mode_name, mode_value)) = local(mode) else {
        return Err(invalid("File stdio requires a named access mode"));
    };
    let expected_mode: Expr = parse_quote!(#flag_name & 3i64);
    let Stmt::Expr(Expr::If(reject), _) = reject else {
        return Err(invalid(
            "File stdio requires the owned access rejection branch",
        ));
    };
    let wanted = syn::LitInt::new(&format!("{access_mode}i64"), stream.span());
    let condition: Expr = parse_quote!(#flag_name & 0x200000i64 != 0i64
        || (#mode_name != #wanted && #mode_name != 2i64));
    let result: Expr = parse_quote!(Ok(#stream));
    if mode_value.to_token_stream().to_string() != expected_mode.to_token_stream().to_string()
        || reject.cond.to_token_stream().to_string() != condition.to_token_stream().to_string()
        || reject.else_branch.is_some()
        || !returns_error(&reject.then_branch)
        || !matches!(success, Stmt::Expr(expression, None)
            if expression.to_token_stream().to_string() == result.to_token_stream().to_string())
    {
        return Err(invalid(
            "File stdio must reject incompatible access and move the successful owner",
        ));
    }
    if stream == flag_name || stream == mode_name || flag_name == mode_name {
        return Err(invalid("File stdio requires distinct owner, flags and mode bindings"));
    }
    let error_type = format_ident!("Constant_{}", error_pin);
    let access_type = format_ident!("Constant_{}", access_pin);
    let access = syn::Ident::new(access, stream.span());
    let record = format_ident!("Record_{}", file);
    let descriptor = syn::LitInt::new(&format!("{fd}u32"), stream.span());
    let failure = errno_projection(error, &error_type);
    let flags_failure = errno_projection(flag_name, &error_type);
    let expected: Block = parse_quote!({
        let #stream = match resource::acquire(#record { access: #access_type::#access },
            unsafe { #fcntl_path(#descriptor, 1030u32, 3u64) }) {
            Ok(#acquired) => #acquired,
            Err(#error) => return Err(#failure),
        };
        let #flag_name = #expected;
        if #flag_name < 0i64 { return Err(#flags_failure); }
        let #mode_name = #expected_mode;
        if #condition { return Err(#error_type::InvalidAccess); }
        Ok(#stream)
    });
    let source = acquisition_tokens(block);
    if source != acquisition_tokens(expected) {
        return Err(invalid("File stdio requires the exact access initializer and error outcomes"));
    }
    Ok(Source { interface, record_impl_hash: file.into(), error_constant_hash: error_pin.into(),
        access_constant_hash: access_pin, standard_descriptor: fd, text: source })
}

/// Describe the exact error cases used at both status checks.
pub fn errno_projection(status: &syn::Ident, error: &syn::Ident) -> Expr {
    parse_quote!(match #status {
        -9i64 => #error::InvalidAccess,
        -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
        -4i64 => #error::Interrupted,
        -28i64 | -122i64 => #error::StorageFull,
        -38i64 | -95i64 => #error::Unsupported,
        _ => #error::Other,
    })
}

/// Remove optional trailing separators before comparing the complete authored body.
fn acquisition_tokens(mut block: Block) -> String {
    struct Separators;
    impl VisitMut for Separators {
        fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
            call.args.pop_punct();
            visit_mut::visit_expr_call_mut(self, call);
        }

        fn visit_expr_struct_mut(&mut self, record: &mut syn::ExprStruct) {
            record.fields.pop_punct();
            visit_mut::visit_expr_struct_mut(self, record);
        }

        fn visit_expr_match_mut(&mut self, branch: &mut syn::ExprMatch) {
            if let Some(last) = branch.arms.last_mut() {
                last.comma = None;
            }
            visit_mut::visit_expr_match_mut(self, branch);
        }
    }
    Separators.visit_block_mut(&mut block);
    block.into_token_stream().to_string()
}

/// Recover the payload of a terminal error expression.
fn returned_error(expression: &Expr) -> Option<&Expr> {
    let Expr::Return(exiting) = expression else {
        return None;
    };
    let Expr::Call(call) = exiting.expr.as_deref()? else {
        return None;
    };
    if call_name(call).as_deref() != Some("Err") || call.args.len() != 1 {
        return None;
    }
    call.args.first()
}

/// Recognize a branch with a single terminal error expression.
fn returns_error(block: &Block) -> bool {
    matches!(block.stmts.as_slice(), [Stmt::Expr(expression, _)] if returned_error(expression).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};
    use crate::named_function_text::NamedFunctionText;
    use crate::semantic_identity::{interface_hash, SemanticFunction};

    /// Restore the exact named row and reject changed sites, pins and publication scope.
    #[test]
    fn file_acquisition_restores_named_source_and_retains_both_fcntl_sites() {
        let manifest = manifest();
        let mut package = crate::Package::empty(manifest.clone());
        let fcntl = crate::parse_function_signature(&manifest, "(fd: U32, cmd: U32, arg: U64) -> I64").unwrap();
        let fcntl = package.stage_function_signature(&fcntl.typed).unwrap();
        let contract = "ab".repeat(32);
        let name = "syscalls.fcntl";
        let reference = PackageCall {
            package_slot: "syscalls".into(), qualified_interface: name.into(),
            required_interface_hash: interface_hash(name, &contract, &fcntl).unwrap(),
            required_contract_hash: contract.clone(), function_signature_hash: fcntl,
        };
        let file = "bc".repeat(32);
        let error = "cd".repeat(32);
        let access = "de".repeat(32);
        let signature = crate::parse_function_signature(&manifest, &format!(
            r#"safe () -> {{"result":[{{"struct_impl_hash":"{file}"}},{{"constant_hash":"{error}"}}]}}"#,
        )).unwrap();
        let record_ty = format_ident!("Record_{}", file);
        let access_ty = format_ident!("Constant_{}", access);
        let error_ty = format_ident!("Constant_{}", error);
        let errno = errno_projection(&parse_quote!(error), &error_ty);
        let flags_errno = errno_projection(&parse_quote!(flags), &error_ty);
        let source = quote::quote!({
            let stream = match resource::acquire(#record_ty { access: #access_ty::ReadOnly },
                unsafe { syscalls::fcntl(0u32, 1030u32, 3u64) }) {
                Ok(owner) => owner,
                Err(error) => return Err(#errno),
            };
            let flags = unsafe { syscalls::fcntl(resource::get(&stream) as U32, 3u32, 0u64) } as I64;
            if flags < 0i64 { return Err(#flags_errno); }
            let mode = flags & 3i64;
            if flags & 0x200000i64 != 0i64 || (mode != 0i64 && mode != 2i64) {
                return Err(#error_ty::InvalidAccess);
            }
            Ok(stream)
        }).to_string();
        let (named, body) = NamedFunctionText::from_file_acquisition(&source, &signature, reference.clone()).unwrap();
        let projected = project_source(&signature.typed, &source).unwrap();
        let mut other = reference.clone();
        other.qualified_interface = "other.fcntl".into();
        assert!(projected.operation(other).is_err());
        let changed = source.replacen("syscalls", "other", 1);
        assert!(project_source(&signature.typed, &changed).is_err());
        let (renamed, renamed_body) = NamedFunctionText::from_file_acquisition(
            &source.replace("stream", "result"), &signature, reference,
        ).unwrap();
        assert_ne!(named.text, renamed.text);
        assert_eq!(body, renamed_body);
        assert_eq!(decode_body(&encode_body(&body).unwrap()).unwrap(), body);
        let signature_pin = package.stage_function_signature(&signature.typed).unwrap();
        let mut function = SemanticFunction::from_projection(
            &signature_pin, body.clone(), &contract, "x86_64", "linux", Some(named),
        )
        .unwrap();
        let renamed_function = SemanticFunction::from_projection(
            &signature_pin, renamed_body, &contract, "x86_64", "linux", Some(renamed),
        )
        .unwrap();
        assert_eq!(function.body_hash, renamed_function.body_hash);
        assert_ne!(function.impl_hash, renamed_function.impl_hash);
        let row = serde_json::to_value(&function).unwrap();
        let encoded = crate::record::encode_unified_function_row(&function.impl_hash, &row).unwrap();
        assert_eq!(crate::record::decode_unified_function_row(&encoded).unwrap(), (function.impl_hash.clone(), row));
        assert!(check_admission(&manifest, &function).is_ok());
        let operation = FileAcquisition::from_body(&body).unwrap();
        let published = package.as_unified_profile().unwrap();
        assert!(check_archive(&published, &function.impl_hash, &operation).is_err());

        let mut altered = body.clone();
        altered["body"]["flags"]["command"] = json!(4);
        assert!(encode_body(&altered).is_err());
        let mut altered = body.clone();
        altered["body"]["exits"][2] = json!("return_owner");
        assert!(encode_body(&altered).is_err());
        let mut altered = body;
        altered["body"]["error"]["constant_hash"] = json!("ff".repeat(32));
        let error = SemanticFunction::from_projection(
            &signature_pin, altered, &contract, "x86_64", "linux", function.named_text.clone(),
        )
        .unwrap_err();
        assert!(matches!(
            error,
            crate::Error::Invalid(ref message) if message == "named text disagrees with semantic function body"
        ), "{error}");
        function.named_text.as_mut().unwrap().package_references.clear();
        assert!(function.validate().is_err());
    }
}
