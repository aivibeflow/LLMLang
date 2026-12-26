//! Canonical Linux File release and a comparison for the archived Darwin release.

use super::{PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::ToTokens;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const DARWIN_KIND: &str = "file_release_darwin_comparison";
pub const ARCHIVED_DARWIN_RECORD: &str =
    "41142a7528b9ef231d508978e271a0bfb8eb2f63e6e3c4ca2d84bae0099cabfb";
const DARWIN_CLOSE_SIGNATURE: &str =
    "28256ef8eefb87be436c57e7744cde3b01b76c54d8974228dbcd4c4bc2841275";
const DARWIN_CLOSE_CONTRACT: &str =
    "a1f5ae672fc23062b8f4fa05074d8b2d983160fca0c8214647e5e33433ef1842";
const DARWIN_CLOSE_INTERFACE: &str =
    "b726b989dc1b20fb41d0d4a263db75c6934faa14bb47010e7f54ef74816d01ac";

/// Encode the exact archived Darwin descriptor release and its retained C interface.
pub fn archived_darwin_comparison_body(close: &PackageCall) -> Result<Value> {
    close.validate()?;
    if close.package_slot != "darwin_io"
        || close.qualified_interface != "darwin_io.close"
        || close.required_interface_hash != DARWIN_CLOSE_INTERFACE
        || close.required_contract_hash != DARWIN_CLOSE_CONTRACT
        || close.function_signature_hash != DARWIN_CLOSE_SIGNATURE
    {
        return Err(invalid(
            "Darwin File release comparison requires the archived close interface",
        ));
    }
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": DARWIN_KIND,
            "receiver": {"parameter": 0, "mode": "exclusive", "record_impl_hash": ARCHIVED_DARWIN_RECORD},
            "field": "fd",
            "close": close,
            "close_result": "discard",
        }
    }))
}

/// Recognize the complete source with its exact exclusive receiver and discarded signed result.
pub fn project_archived_darwin(
    source: &str,
    signature: &crate::FunctionSignature,
    close: &PackageCall,
) -> Result<Value> {
    let expected_signature = crate::parse_function_signature(
        &super::file_acquisition::manifest(),
        &format!(
            r#"safe (self: {{"borrow":"exclusive","type":{{"struct_impl_hash":"{ARCHIVED_DARWIN_RECORD}"}}}}) -> Unit"#
        ),
    )?;
    let expected = darwin_block();
    let parsed: Block = syn::parse_str(source)
        .map_err(|_| invalid("invalid archived Darwin File release source"))?;
    if signature.typed != expected_signature.typed
        || parsed.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(invalid(
            "changed archived Darwin File release signature or source",
        ));
    }
    archived_darwin_comparison_body(close)
}

pub(super) fn darwin_block() -> Block {
    let expected: Block = parse_quote!({
        let _ = resource::release(self, |fd| unsafe { darwin_io::close(fd) });
    });
    expected
}

/// Check the comparison body by exact reconstruction from its typed retained reference.
pub(crate) fn check_darwin_comparison_body(ast: &Value) -> Result<()> {
    let close: PackageCall = serde_json::from_value(ast["body"]["close"].clone())?;
    if archived_darwin_comparison_body(&close)? != *ast {
        return Err(invalid(
            "noncanonical archived Darwin File release comparison",
        ));
    }
    Ok(())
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
    let name = "syscalls.close";
    if close.package_slot != "syscalls"
        || close.qualified_interface != name
        || close.required_interface_hash != crate::semantic_identity::interface_hash(
            name, &close.required_contract_hash, &close.function_signature_hash,
        )?
    {
        return Err(invalid("File release requires the exact close interface"));
    }
    crate::resolve_function_signature(
        &super::file_acquisition::manifest(), &close.function_signature_hash, "(fd: U32) -> I64",
    )?;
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

/// Verify the local metadata carried for replay of an archived cleanup.
pub(crate) fn check_archive(package: &crate::Package, implementation: &str, close: &PackageCall) -> Result<()> {
    let pinned = package.tables["imports"].values().any(|row| {
        row["library"] == close.package_slot && row["type"] == "native_package" && row["version"].is_string()
    });
    let bound = package.tables["bindings"].values().any(|row| {
        row["impl_hash"] == implementation && row["arch"] == "x86_64" && row["os"] == "linux"
            && row["interface_hash"].as_str().and_then(|key| package.tables["interfaces"].get(key))
                .is_some_and(|interface| interface["name"] == "stdlib.File.dispose")
    });
    let mut edges = package.tables["verification_obligations"].values().filter(|row| {
        row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation
    });
    if !pinned || !bound || !edges.next().is_some_and(|row| {
        row["caller_required_contract_hash"] == close.required_contract_hash
    }) || edges.next().is_some() {
        return Err(invalid("File release archive requires its associated binding, pinned close import and one call obligation"));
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
        let mut function = SemanticFunction::new(&cleanup_pin, body, &contract, "x86_64", "linux").unwrap();
        function.named_text = Some(text.clone());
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

    /// Guard the comparison codec and every production row or graph admission path.
    #[test]
    fn archived_darwin_release_is_a_comparison_only() -> Result<()> {
        let manifest = super::super::file_acquisition::manifest();
        let prototype = format!(
            r#"safe (self: {{"borrow":"exclusive","type":{{"struct_impl_hash":"{ARCHIVED_DARWIN_RECORD}"}}}}) -> Unit"#
        );
        let signature = crate::parse_function_signature(&manifest, &prototype)?;
        let close = PackageCall {
            package_slot: "darwin_io".into(),
            qualified_interface: "darwin_io.close".into(),
            required_interface_hash: DARWIN_CLOSE_INTERFACE.into(),
            required_contract_hash: DARWIN_CLOSE_CONTRACT.into(),
            function_signature_hash: DARWIN_CLOSE_SIGNATURE.into(),
        };
        let source = "{ let _ = resource::release(self, |fd| unsafe { darwin_io::close(fd) }); }";
        let body = project_archived_darwin(source, &signature, &close)?;
        assert_eq!(decode_body(&encode_body(&body)?)?, body);
        assert_eq!(
            crate::semantic_identity::body_hash(&body)?,
            "5fcc7c8ac03f4fad8ab5cacad8be59d8fabe58d5b6df57c5471153fb5ed1b529"
        );
        let shared = crate::parse_function_signature(
            &manifest,
            &prototype.replace("exclusive", "shared"),
        )?;
        assert!(project_archived_darwin(source, &shared, &close).is_err());
        let mut wrong_close = body.clone();
        wrong_close["body"]["close"]["required_contract_hash"] = json!("aa".repeat(32));
        assert!(encode_body(&wrong_close).is_err());
        assert!(FileRelease::from_body(&body).is_err());
        assert!(FileRelease::close_requirement(&body)?.is_none());

        for (arch, os) in [("aarch64", "macos"), ("x86_64", "linux")] {
            let mut package = crate::Package::empty(manifest.clone()).as_unified_profile()?;
            let signature = package.stage_function_signature(&signature.typed)?;
            let function = SemanticFunction::new(&signature, body.clone(), &"bb".repeat(32), arch, os)?;
            let row = function.to_row()?;
            let storage =
                crate::unified_record_proto_json(&manifest, "functions", &function.impl_hash, &row);
            package
                .tables
                .get_mut("functions")
                .expect("unified function table")
                .insert(function.impl_hash, row);
            for result in [
                storage.map(|_| ()),
                crate::Graph::from_named_package(&package, Some("stdlib")).map(|_| ()),
                crate::Graph::from_linked_package(&package, Some("stdlib")).map(|_| ()),
            ] {
                assert!(result.is_err_and(|error| error.to_string().contains("only for comparison")));
            }
        }
        Ok(())
    }
}
