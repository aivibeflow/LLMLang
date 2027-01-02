//! Canonical Linux File release and the Darwin release source block.

use crate::canonical_ast::scoped_syscall::DescriptorUse;
use super::{PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(super) fn darwin_block(provider: &syn::Path) -> Block {
    let expected: Block = parse_quote!({
        let _ = resource::release(self, |fd| unsafe { #provider::close(fd) });
    });
    expected
}

/// The exact record slot and retained close prototype of a File cleanup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileRelease {
    pub record_impl_hash: String,
    pub field: String,
    pub close: PackageCall,
}

impl FileRelease {
    /// Recover the retained package call from the closed File release form.
    pub fn close_requirement(ast: &Value) -> Result<Option<PackageCall>> {
        if ast["body"]["kind"] != "file_release" {
            return Ok(None);
        }
        Ok(Some(Self::from_body(ast)?.close))
    }

    /// Build the closed operation with an exclusive receiver and discarded callback status.
    pub fn canonical_body(&self) -> Result<Value> {
        crate::check_hash(&self.record_impl_hash)?;
        if !crate::structure::identifier(&self.field) {
            return Err(invalid("File release requires an exact field"));
        }
        check_close(&self.close)?;
        Ok(json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {
                "kind": "file_release",
                "receiver": {"parameter": 0, "mode": "exclusive", "record_impl_hash": self.record_impl_hash},
                "field": self.field,
                "close": self.close,
                "close_result": "discard",
            },
        }))
    }

    /// Decode the canonical form while rejecting changes to its fixed ownership semantics.
    pub fn from_body(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let release: Self = serde_json::from_value(json!({
            "record_impl_hash": body["receiver"]["record_impl_hash"],
            "field": body["field"],
            "close": body["close"],
        }))?;
        if release.canonical_body()? != *ast {
            return Err(invalid("noncanonical File release body"));
        }
        Ok(release)
    }
}

/// Validate the exact retained Linux close interface used by File operations.
pub(super) fn check_close(close: &PackageCall) -> Result<()> {
    close.validate()?;
    let name = &close.qualified_interface;
    if !DescriptorUse::RELEASE.matches(close)
        || close.required_interface_hash != crate::semantic_identity::interface_hash(
            name, &close.required_contract_hash, &close.function_signature_hash,
        )?
    {
        return Err(invalid("File release requires the exact close interface"));
    }
    DescriptorUse::RELEASE.check_detached(close)?;
    Ok(())
}

/// Admit only the exact named Linux form in the unified function codec.
pub(crate) fn check_admission(
    manifest: &crate::Manifest, function: &crate::semantic_identity::SemanticFunction,
) -> Result<()> {
    if function.canonical_body["body"]["kind"] != "file_release" {
        return Ok(());
    }
    if manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
        || function.named_text.is_none()
    {
        return Err(invalid("functions: File release requires exact named Linux x86-64 cleanup"));
    }
    Ok(())
}

/// An archived File method keeps a concrete receiver. A common interface
/// selects that declaration through the same version and target ABI.
pub(super) fn matches_prototype(
    package: &crate::Package, binding: &Value, interface: &Value, function: &Value,
) -> bool {
    let (Some(version), Ok(scope)) =
        (binding["version_hash"].as_str(), crate::target_scope(binding))
    else { return false };
    crate::signature_bindings::check_binding(package, interface, function, Some(version), scope).is_ok()
}

/// Verify the local metadata carried for replay of an archived cleanup.
pub(crate) fn check_archive(package: &crate::Package, implementation: &str, close: &PackageCall) -> Result<()> {
    DescriptorUse::RELEASE.check_signature(package, &close.function_signature_hash)?;
    let pinned = package.tables["imports"].values().any(|row| {
        row["library"] == close.package_slot && row["type"] == "native_package" && row["version"].is_string()
    });
    let reject = || invalid("File release archive requires its associated binding, pinned close import and one call obligation");
    let function = package.tables["functions"].get(implementation).ok_or_else(reject)?;
    let release = FileRelease::from_body(&function["canonical_body"])?;
    let declaration = &package.tables["structures"]
        .get(&release.record_impl_hash)
        .ok_or_else(reject)?["canonical_declaration"];
    let name = declaration["name"].as_str().ok_or_else(reject)?;
    let operation = declaration["cleanup"].as_str().ok_or_else(reject)?;
    super::file_close::descriptor_owner(package, &release.record_impl_hash, &release.field)?;
    if &release.close != close || !crate::structure::identifier(operation) {
        return Err(reject());
    }
    let qualified = format!("{name}.{operation}");
    let mut bindings = package.tables["bindings"].values().filter(|row| {
        row["arch"] == "x86_64" && row["os"] == "linux"
            && row["interface_hash"].as_str().and_then(|key| package.tables["interfaces"].get(key))
                .is_some_and(|interface| interface["name"] == qualified
                    && matches_prototype(package, row, interface, function))
    });
    let bound = bindings
        .next()
        .is_some_and(|row| row["impl_hash"] == implementation)
        && bindings.next().is_none();
    let mut edges = package.tables["verification_obligations"].values().filter(|row| {
        row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation
    });
    if !pinned || !bound || !edges.next().is_some_and(|row| {
        row["caller_required_contract_hash"] == close.required_contract_hash
    }) || edges.next().is_some() {
        return Err(reject());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{canonical_ast::{decode_body, encode_body}, semantic_identity::{interface_hash, SemanticFunction}};

    /// Exercise the independent codec and reject an unattached archive cleanup.
    #[test]
    fn file_release_rejects_mutated_ownership_and_interface() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let mut package = crate::Package::empty(manifest.clone());
        let signature = crate::parse_function_signature(&manifest, "(fd: U32) -> I64").unwrap();
        let signature = package.stage_function_signature(&signature.typed).unwrap();
        let contract = "bc".repeat(32);
        let release = FileRelease {
            record_impl_hash: "ab".repeat(32),
            field: "fd".into(),
            close: PackageCall {
                package_slot: "syscalls".into(),
                qualified_interface: "syscalls.close".into(),
                required_interface_hash: interface_hash("syscalls.close", &contract, &signature).unwrap(),
                required_contract_hash: contract.clone(),
                function_signature_hash: signature,
            },
        };
        let body = release.canonical_body().unwrap();
        assert_eq!(decode_body(&encode_body(&body).unwrap()).unwrap(), body);
        assert_eq!(FileRelease::from_body(&body).unwrap(), release);
        let mut altered = body.clone();
        altered["body"]["receiver"]["mode"] = json!("shared");
        assert!(encode_body(&altered).is_err());
        altered = body.clone();
        altered["body"]["receiver"]["parameter"] = json!(1);
        assert!(encode_body(&altered).is_err());
        altered = body.clone();
        altered["body"]["close_result"] = json!("return");
        assert!(encode_body(&altered).is_err());
        altered = body.clone();
        altered["body"]["close"]["qualified_interface"] = json!("syscalls.open");
        assert!(encode_body(&altered).is_err());
        let prototype = format!(r#"safe (self: {{"borrow":"exclusive","type":{{"struct_impl_hash":"{}"}}}}) -> Unit"#,
            release.record_impl_hash);
        let cleanup_signature = crate::parse_function_signature(&package.manifest, &prototype).unwrap();
        let cleanup_pin = package.stage_function_signature(&cleanup_signature.typed).unwrap();
        let source = "{resource::release(self, |handle| unsafe {syscalls::close(handle)});}";
        let text = crate::named_function_text::NamedFunctionText::from_file_release(source, &cleanup_signature, &release)
            .unwrap().unwrap();
        assert!(text.text.contains("| handle |"));
        text.check_signature(&cleanup_signature).unwrap();
        let renamed = crate::named_function_text::NamedFunctionText::from_file_release(
            &source.replace("handle", "fd"), &cleanup_signature, &release,
        ).unwrap().unwrap();
        assert_ne!(text.text, renamed.text);
        assert_eq!(text.project(&contract).unwrap(), renamed.project(&contract).unwrap());
        // The physical slot is independent of the spelling of the closure parameter.
        let mut alternate = release.clone();
        alternate.field = "handle_slot".into();
        let named = crate::named_function_text::NamedFunctionText::from_file_release(
            source,
            &cleanup_signature,
            &alternate,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            named.project(&contract).unwrap(),
            alternate.canonical_body().unwrap()
        );
        let other = SemanticFunction::from_projection(
            &cleanup_pin,
            alternate.canonical_body().unwrap(),
            &contract,
            "x86_64",
            "linux",
            Some(named.clone()),
        )
        .unwrap();
        let bytes =
            crate::record::encode_unified_function_row(&other.impl_hash, &other.to_row().unwrap())
                .unwrap();
        let (_, restored) = crate::record::decode_unified_function_row(&bytes).unwrap();
        assert_eq!(
            restored["canonical_body"],
            alternate.canonical_body().unwrap()
        );
        assert!(
            crate::named_function_text::NamedFunctionText::from_file_release(
                &named.text,
                &cleanup_signature,
                &release,
            )
            .is_err()
        );
        let mut forged = other;
        forged.named_text.as_mut().unwrap().text = named.text.replace("handle_slot", "other_slot");
        assert!(forged.validate().is_err());
        let function = SemanticFunction::from_projection(
            &cleanup_pin, body, &contract, "x86_64", "linux", Some(text.clone()),
        )
        .unwrap();
        let row = serde_json::to_value(&function).unwrap();
        let encoded = crate::record::encode_unified_function_row(&function.impl_hash, &row).unwrap();
        let (restored, logical) = crate::record::decode_unified_function_row(&encoded).unwrap();
        assert_eq!(restored, function.impl_hash);
        assert_eq!(logical, row);
        for altered_source in [text.text.replace("unsafe", ""),
            text.text.replace("close (handle)", "close (0)"), source.into()] {
            assert_ne!(altered_source, text.text);
            let mut changed = function.clone();
            changed.named_text.as_mut().unwrap().text = altered_source;
            assert!(changed.validate().is_err());
        }
        let mut missing = function.clone();
        missing.named_text.as_mut().unwrap().package_references.clear();
        assert!(missing.validate().is_err());
        let mut wrong_receiver = function.clone();
        wrong_receiver.named_text.as_mut().unwrap().scalar_signature =
            Some(prototype.replace(&release.record_impl_hash, &"ff".repeat(32)));
        assert!(wrong_receiver.validate().is_err());
        crate::check_semantic_record(crate::WireProfile::Unified, &manifest,
            "functions", &function.impl_hash, &row, false).unwrap();
        crate::check_semantic_record(crate::WireProfile::Unified, &manifest,
            "functions", &function.impl_hash, &row, true).unwrap();
        let package = package.as_unified_profile().unwrap();
        let error = check_archive(&package, &function.impl_hash, &release.close).unwrap_err();
        assert!(error.to_string().contains("requires its associated binding"), "{error}");
    }
}
