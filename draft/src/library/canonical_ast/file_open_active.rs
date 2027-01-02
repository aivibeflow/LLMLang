//! Linux File open requires one local C-string conversion and three syscall interfaces.
use super::{file_open, scoped_syscall::DescriptorUse, PackageCall};
use crate::{invalid, semantic_identity::interface_hash, FunctionSignature, Result};

use serde_json::{json, Value};

pub const KIND: &str = "file_open";
pub fn open_contract() -> &'static str {
    crate::named_function_text::empty_function_contract()
}
/// Stable archive and evidence keys in operand order. Only the typed use
/// selects a provider operation, independently of the key spelling.
pub const SITES: [(&str, DescriptorUse); 3] = [
    ("openat", DescriptorUse::PATH_ALLOCATION),
    ("stat", DescriptorUse::PATH_METADATA),
    ("fstat", DescriptorUse::DESCRIPTOR_METADATA),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inputs {
    pub options: String,
    pub access: String,
    pub creation: String,
    pub error: String,
    pub path: super::DirectCall,
}

fn checked(value: &Value) -> Result<String> {
    let hash = value.as_str().ok_or_else(|| invalid("missing open type"))?;
    crate::check_hash(hash)?;
    Ok(hash.into())
}

impl Inputs {
    pub fn from_body(ast: &Value) -> Result<Self> {
        let types = &ast["body"]["types"];
        let path: super::DirectCall = serde_json::from_value(ast["body"]["path"]["reference"].clone())?;
        path.validate()?;
        Ok(Self {
            options: checked(&types["open_options"])?,
            access: checked(&types["access"])?,
            creation: checked(&types["creation"])?,
            error: checked(&types["error"])?,
            path,
        })
    }

    fn from_source(source: &str, signature: &Value, path: super::DirectCall) -> Result<Self> {
        path.validate()?;
        let block = syntax(source)?;
        let enum_type = |index: usize| -> Result<String> {
            let syn::Stmt::Local(local) = &block.stmts[index] else { return Err(invalid("expected enum match")) };
            let init = local.init.as_ref().ok_or_else(|| invalid("missing enum match"))?;
            let syn::Expr::Match(branch) = init.expr.as_ref() else { return Err(invalid("expected enum match")) };
            let Some(syn::Pat::Path(first)) = branch.arms.first().map(|arm| &arm.pat) else {
                return Err(invalid("expected unit variant"));
            };
            let prefix = first.path.segments[0].ident.to_string();
            let hash = prefix.strip_prefix("Constant_").ok_or_else(|| invalid("expected enum type"))?;
            crate::check_hash(hash)?;
            Ok(hash.into())
        };
        Ok(Self {
            options: checked(&signature["parameters"][1]["type"]["struct_impl_hash"])?,
            error: checked(&signature["result"]["result"][1]["constant_hash"])?,
            access: enum_type(2)?,
            creation: enum_type(3)?,
            path,
        })
    }

    pub fn check(&self, package: &crate::Package, source: &str) -> Result<()> {
        let fail = || invalid("inconsistent open operand declaration or local conversion");
        let opts = package.tables["structures"].get(&self.options).ok_or_else(fail)?;
        let fields = opts["canonical_declaration"]["fields"].as_array().ok_or_else(fail)?;
        for (member, ty) in [
            ("access", json!({"constant_hash": self.access})),
            ("creation", json!({"constant_hash": self.creation})),
            ("append", json!("Bool")), ("truncate", json!("Bool")),
        ] {
            if fields.len() != 4 || !fields.iter().any(|f| f["name"] == member && f["type"] == ty) {
                return Err(fail());
            }
        }
        for (pin, required, exhaustive) in [
            (&self.access, &["ReadOnly", "WriteOnly", "ReadWrite"][..], true),
            (&self.creation, &["OpenExisting", "OpenOrCreate", "CreateNew"][..], true),
            (&self.error, &["InvalidInput", "NotFound", "AlreadyExists", "NotRegularFile", "PermissionDenied",
                "Interrupted", "StorageFull", "Unsupported", "Other"][..], false),
        ] {
            let row = package.tables["constants"].get(pin).ok_or_else(fail)?;
            let name = row["name"].as_str().ok_or_else(fail)?;
            crate::constant::validate_row(pin, name, &row["canonical_declaration"])?;
            let variants = row["canonical_declaration"]["variants"].as_array().ok_or_else(fail)?;
            if (exhaustive && variants.len() != required.len())
                || !required.iter().all(|name| variants.iter().any(|v| v["name"] == *name && v["payload"] == json!([]))) {
                return Err(fail());
            }
        }
        if conversion(package, source)? != self.path { return Err(fail()); }
        Ok(())
    }
}

fn syntax(source: &str) -> Result<syn::Block> {
    syn::parse_str::<syn::Block>(source).ok().filter(|b| b.stmts.len() >= 4)
        .ok_or_else(|| invalid("invalid open source"))
}

pub(super) fn conversion_path(source: &str) -> Result<syn::Path> {
    let block = syntax(source)?;
    let fail = || invalid("missing qualified conversion");
    let syn::Stmt::Local(local) = &block.stmts[1] else { return Err(fail()) };
    let syn::Expr::Match(branch) = local.init.as_ref().ok_or_else(fail)?.expr.as_ref() else { return Err(fail()) };
    let syn::Expr::Call(call) = branch.expr.as_ref() else { return Err(fail()) };
    let syn::Expr::Path(path) = call.func.as_ref() else { return Err(fail()) };
    if path.qself.is_some() || path.path.leading_colon.is_some() || path.path.segments.len() < 2
        || path.path.segments.iter().any(|s| !s.arguments.is_empty()) { return Err(fail()); }
    Ok(path.path.clone())
}

pub fn conversion(package: &crate::Package, source: &str) -> Result<super::DirectCall> {
    let name = conversion_path(source)?.segments.iter().map(|s| s.ident.to_string()).collect::<Vec<_>>().join(".");
    let fail = || invalid("missing or ambiguous local path conversion");
    let mut bindings = package.tables["bindings"].values().filter_map(|binding| {
        let api = package.tables["interfaces"].get(binding["interface_hash"].as_str()?)?;
        (api["name"] == name && binding["arch"] == "x86_64" && binding["os"] == "linux").then_some((binding,api))
    });
    let (binding, api) = bindings.next().ok_or_else(fail)?;
    let id = checked(&binding["impl_hash"])?;
    let function = package.tables["functions"].get(&id).ok_or_else(fail)?;
    if bindings.next().is_some() || api["function_signature_hash"] != function["function_signature_hash"]
        || api["public_contract_hash"] != function["provided_contract_hash"]
        || !super::c_string::is_signature(&package.function_signature(function)?)
        || crate::target_scope(function)? != ("x86_64", "linux")
    { return Err(fail()); }
    Ok(super::DirectCall { impl_hash: id, required_contract_hash: checked(&api["public_contract_hash"])? })
}

pub(crate) fn signature(record: &str, path: &str, options: &str, options_type: &str, error_type: &str) -> String {
    open_prototype(&serde_json::json!({"struct_impl_hash":record}), path, options, options_type, error_type)
}

pub(super) fn open_prototype(record: &Value, path: &str, options: &str, options_type: &str, error_type: &str) -> String {
    format!(
        r#"safe ({path}: ByteSlice, {options}: {{"struct_impl_hash":"{options_type}"}}) -> {{"result":[{record},{{"constant_hash":"{error_type}"}}]}}"#
    )
}

fn attach(references: &[PackageCall], record: &str, inputs: &Inputs) -> Result<Value> {
    let mut ast = file_open::branch_tree(record, inputs)?;
    let body = ast["body"].as_object_mut().unwrap();
    body.insert(
        "path".into(),
        json!({"kind": "direct_call", "reference": inputs.path}),
    );
    if references.len() != SITES.len() {
        return Err(invalid("File open requires three syscall references"));
    }
    for ((key, required), call) in SITES.into_iter().zip(references) {
        call.validate()?;
        let name = &call.qualified_interface;
        if !required.matches(call)
            || call.required_contract_hash != open_contract()
            || call.required_interface_hash
                != interface_hash(&name, open_contract(), &call.function_signature_hash)?
        {
            return Err(invalid("incorrect File open syscall requirement"));
        }
        required.check_detached(call)?;
        body.insert(
            key.into(),
            json!({"kind": "package_call", "reference": call}),
        );
    }
    Ok(ast)
}

/// Check both exclusive metadata buffers and all uses of their bindings.
pub fn project(
    source: &str,
    prototype: &FunctionSignature,
    references: &[PackageCall],
    path: super::DirectCall,
) -> Result<Value> {
    Ok(project_named(source, prototype, references, path)?.1)
}

pub(crate) fn project_named(
    source: &str,
    prototype: &FunctionSignature,
    references: &[PackageCall],
    path: super::DirectCall,
) -> Result<(String, Value)> {
    if !matches_signature(&prototype.typed)? || source.len() > crate::MAX_RECORD {
        return Err(invalid("File open requires its exact safe Linux prototype"));
    }
    let pin = prototype.typed["result"]["result"][0]["struct_impl_hash"]
        .as_str()
        .ok_or_else(|| invalid("missing owner"))?;
    let inputs = Inputs::from_source(source, &prototype.typed, path)?;
    let text = file_open::check_source(source, pin, &prototype.typed, &inputs, references)?;
    Ok((text, attach(references, pin, &inputs)?))
}

pub fn matches_signature(typed: &Value) -> Result<bool> {
    let Some(pin) = typed["result"]["result"][0]["struct_impl_hash"].as_str() else {
        return Ok(false);
    };
    let Some([path, options]) = typed["parameters"].as_array().map(Vec::as_slice) else {
        return Ok(false);
    };
    let (Some(path), Some(options)) = (path["name"].as_str(), options["name"].as_str()) else {
        return Ok(false);
    };
    let (Some(opts), Some(error)) = (typed["parameters"][1]["type"]["struct_impl_hash"].as_str(),
        typed["result"]["result"][1]["constant_hash"].as_str()) else { return Ok(false); };
    Ok(path != options
        && crate::structure::identifier(path)
        && crate::structure::identifier(options)
        && crate::function_signature_text(typed)? == signature(pin, path, options, opts, error))
}

pub fn record(ast: &Value) -> Result<&str> {
    let pin = ast["body"]["types"]["file"]
        .as_str()
        .ok_or_else(|| invalid("missing open result type"))?;
    crate::check_hash(pin)?;
    Ok(pin)
}

pub fn references(ast: &Value) -> Result<Vec<PackageCall>> {
    let calls = SITES
        .iter()
        .map(|(key, _)| serde_json::from_value(ast["body"][*key]["reference"].clone()))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if attach(&calls, record(ast)?, &Inputs::from_body(ast)?)? != *ast {
        return Err(invalid("changed File open branch, layout or call"));
    }
    Ok(calls)
}

pub(crate) fn canonical_body(ast: &Value) -> Result<Value> {
    references(ast)?;
    Ok(ast.clone())
}

/// Published open requires one exact export, the local conversion, three
/// retained interfaces and one compatibility obligation for each call.
pub(crate) fn check_archive(package: &crate::Package, id: &str, row: &Value) -> Result<()> {
    use crate::unified_imports::{from_rows, resolve_import, ImportType};
    let imports = from_rows(&package.tables["imports"], true)?;
    let import = resolve_import(&imports, &crate::linux_review::selected()?.descriptor.owner, ImportType::NativePackage)?;
    let mut bindings = package.tables["bindings"]
        .values()
        .filter(|binding| binding["impl_hash"] == id);
    let inputs = Inputs::from_body(&row["canonical_body"])?;
    inputs.check(package, row["named_text"]["text"].as_str().ok_or_else(|| invalid("missing open text"))?)?;
    let pin = record(&row["canonical_body"])?;
    let declaration = &package.tables["structures"]
        .get(pin)
        .ok_or_else(|| invalid("missing open owner"))?["canonical_declaration"];
    let owner = declaration["name"]
        .as_str()
        .and_then(|name| name.rsplit_once('.'))
        .ok_or_else(|| invalid("invalid open owner"))?
        .0;
    if declaration["resource"]["profile"] != "linux_file_descriptor"
        || declaration["copy_policy"] != "forbidden"
        || !declaration["cleanup"].is_string()
        || !declaration["fields"].as_array().is_some_and(|fields| {
            fields.len() == 2
                && fields
                    .iter()
                    .any(|f| f["name"] == declaration["resource"]["field"] && f["type"] == "I32")
                && fields
                    .iter()
                    .any(|f| f["name"] == "access" && f["type"]["constant_hash"] == inputs.access)
        })
    {
        return Err(invalid("incorrect open descriptor profile"));
    }
    let exact = bindings.next().is_some_and(|binding| {
        binding["arch"] == "x86_64"
            && binding["os"] == "linux"
            && binding["interface_hash"]
                .as_str()
                .and_then(|key| package.tables["interfaces"].get(key))
                .is_some_and(|api| {
                    api["name"].as_str().is_some_and(|name|
                        crate::unified_imports::slot_prefixes_interface(owner, name).unwrap_or(false))
                        && super::file_release::matches_prototype(package, binding, api, row)
                        && api["public_contract_hash"] == open_contract()
                })
    });
    let calls = references(&row["canonical_body"])?;
    for ((_, required), call) in SITES.into_iter().zip(&calls) {
        required.check_signature(package, &call.function_signature_hash)?;
    }
    let edges: Vec<_> = package.tables["verification_obligations"]
        .values()
        .filter(|edge| edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == id)
        .collect();
    if !exact
        || bindings.next().is_some()
        || import.version.is_none()
        || calls
            .iter()
            .any(|call| !package.tables["interfaces"].contains_key(&call.required_interface_hash))
        || !package.tables["functions"].contains_key(&inputs.path.impl_hash)
        || edges.len() != 4
        || edges
            .iter()
            .filter(|edge| {
                edge["callee_impl_hash"] == inputs.path.impl_hash
                    && edge["caller_required_contract_hash"] == inputs.path.required_contract_hash
            })
            .count()
            != 1
        || edges
            .iter()
            .filter(|edge| edge["caller_required_contract_hash"] == open_contract())
            .count()
            != 3
    {
        return Err(invalid(
            "File open archive requires its public binding, providers and four exact calls",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::file_acquisition;
    const PROTOTYPES: [&str; 3] = [
        "(dfd: I32, path: CString, flags: I32, mode: U16) -> I64",
        "(filename: CString, statbuf: MutPtr<stat>) -> I64",
        "(fd: U32, statbuf: MutPtr<stat>) -> I64",
    ];
    use crate::{
        canonical_ast::{decode_body, encode_body},
        semantic_identity::{body_hash, SemanticFunction},
    };

    #[test]
    fn open_requires_typed_flags_from_the_selected_descriptor_provider() -> Result<()> {
        let owner = &crate::linux_review::selected()?.descriptor.owner;
        let calls = ["openat", "stat", "fstat"].into_iter().zip(PROTOTYPES).map(|(role, prototype)| {
            let name = crate::linux_review::interface(role)?;
            let signature = crate::signature::digest(&file_acquisition::manifest(), prototype);
            Ok(PackageCall {
                package_slot: owner.clone(),
                required_interface_hash: interface_hash(&name, open_contract(), &signature)?,
                qualified_interface: name,
                required_contract_hash: open_contract().into(),
                function_signature_hash: signature,
            })
        }).collect::<Result<Vec<_>>>()?;
        let inputs = Inputs {
            options: "11".repeat(32), access: "22".repeat(32), creation: "33".repeat(32),
            error: "44".repeat(32),
            path: super::super::DirectCall {
                impl_hash: "55".repeat(32), required_contract_hash: open_contract().into(),
            },
        };
        let ast = attach(&calls, &"66".repeat(32), &inputs)?;
        assert_eq!(references(&ast)?, calls);
        for (namespace, kind, value) in [
            (owner.as_str(), "I32", "438"),
            (owner.as_str(), "U16", "439"),
            ("another_provider", "U16", "438"),
        ] {
            let mut changed = ast.clone();
            let declaration = crate::constant::Declaration::Literal {
                kind: kind.into(), value: json!(value),
            };
            let row = crate::constant::row(&format!("{namespace}.LINUX_CREATION_MODE"), &declaration)?;
            changed["body"]["open"]["arguments"][3] = row["constant_hash"].clone();
            assert!(references(&changed).is_err());
        }
        let mut swapped = ast;
        swapped["body"]["flags"]["fixed"].as_array_mut().unwrap().swap(0, 1);
        assert!(references(&swapped).is_err());
        Ok(())
    }

    #[test]
    fn metadata_abi_binds_the_output_and_padding_to_the_exact_wrapper() -> Result<()> {
        let packet: Value = serde_json::from_str(include_str!(
            "../../../spec/linux-x86_64/linux_metadata.json"
        ))?;
        for (role, source) in [
            ("stat", "{ builtin::syscall(4, filename, statbuf) }"),
            ("fstat", "{ builtin::syscall(5, fd, statbuf) }"),
        ] {
            let wrapper = &packet["wrappers"][role];
            let ast = &wrapper["ordinary"]["canonical_ast"];
            assert_eq!(decode_body(&encode_body(ast)?)?, *ast);
            assert_eq!(body_hash(ast)?, wrapper["ordinary"]["body_hash"]);
            let signature = wrapper["signature_hash"].as_str().unwrap();
            let exact = super::super::dependent_call::reviewed_wrapper(wrapper, source)?;
            assert_eq!(exact.provided_contract_hash, open_contract());
            super::super::dependent_call::check_admission(&exact)?;
            for (pointer, changed) in [
                ("/body/parameters/1", json!("ScopedCString")),
                ("/body/parameters/1", json!("WriteBuffer<2>")),
                ("/body/statements/0/value/arguments/2/id", json!(0)),
                ("/body/statements/0/value/arguments/3/value", json!("144")),
                ("/body/statements/0/value/arguments/6/value", json!("1")),
                (
                    "/body/statements/0/value/signature/abi_operands/2/kind",
                    json!("word"),
                ),
            ] {
                let mut bad = ast.clone();
                *bad.pointer_mut(pointer).unwrap() = changed;
                assert!(
                    body_hash(&bad).is_err(),
                    "accepted {role} mutation at {pointer}"
                );
            }
            let changed = SemanticFunction::from_projection(
                signature,
                ast.clone(),
                &"ab".repeat(32),
                "x86_64",
                "linux",
                exact.named_text.clone(),
            )?;
            assert!(super::super::dependent_call::check_admission(&changed).is_err());
        }
        Ok(())
    }
}
