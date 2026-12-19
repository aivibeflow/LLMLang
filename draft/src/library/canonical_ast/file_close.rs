//! Comparison projection for the owned Linux File close operation.

use super::{
    file_release::check_close, file_transfer::ErrnoArm, PackageCall, AST_ENCODING_VERSION,
};
use crate::{
    invalid,
    structure::{receiver_type, ReceiverMode},
    Result,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, LitInt};

const ERRNO: &[(&[i64], &str)] = &[
    (&[-1, -13, -30], "PermissionDenied"),
    (&[-4], "Interrupted"),
    (&[-28, -122], "StorageFull"),
    (&[-38, -95], "Unsupported"),
];

/// Read the exact owned File input and nominal error type of the archived close.
pub(crate) fn prototype(signature: &Value) -> Option<(&str, &str)> {
    let [file] = signature["parameters"].as_array()?.as_slice() else {
        return None;
    };
    let [unit, error] = signature["result"]["result"].as_array()?.as_slice() else {
        return None;
    };
    let (record, ReceiverMode::Owned) = receiver_type(&file["type"])? else {
        return None;
    };
    if signature["safety"] != "safe"
        || signature.get("callable_kind").is_some()
        || signature.get("type_parameters").is_some()
        || file["name"] != "file"
        || unit != "Unit"
        || error.as_object()?.len() != 1
    {
        return None;
    }
    Some((record, error["constant_hash"].as_str()?))
}

/// Reconstruct the exact consuming close operation and its ordered public outcomes.
fn body(record: &str, error: &str, close: &PackageCall) -> Result<Value> {
    crate::check_hash(record)?;
    crate::check_hash(error)?;
    check_close(close)?;
    let errno: Vec<_> = ERRNO
        .iter()
        .map(|(values, variant)| ErrnoArm {
            values: values.to_vec(),
            variant: (*variant).into(),
        })
        .collect();
    Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": "file_close",
        "receiver": {"parameter": 0, "mode": "owned", "record_impl_hash": record},
        "error": {"constant_hash": error},
        "close": {"kind": "package_call", "reference": close},
        "field": "fd",
        "release": "vacate_before_close",
        "status": ["negative_errno", "nonnegative_unit"],
        "errno": errno,
        "otherwise": "Other",
    }}))
}

/// Rebuild a decoded comparison body and reject any altered fields.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let node = &ast["body"];
    let record = node["receiver"]["record_impl_hash"]
        .as_str()
        .ok_or_else(|| invalid("missing owned File pin"))?;
    let error = node["error"]["constant_hash"]
        .as_str()
        .ok_or_else(|| invalid("missing File close error pin"))?;
    let close = serde_json::from_value(node["close"]["reference"].clone())?;
    let canonical = body(record, error, &close)?;
    if canonical != *ast {
        return Err(invalid("noncanonical explicit File close"));
    }
    Ok(canonical)
}

/// Extract the exact package requirement after checking the whole owned close node.
pub fn close_requirement(ast: &Value) -> Result<Option<PackageCall>> {
    if ast["body"]["kind"] != "file_close" {
        return Ok(None);
    }
    let canonical = canonical_body(ast)?;
    Ok(Some(serde_json::from_value(
        canonical["body"]["close"]["reference"].clone(),
    )?))
}

/// Limit persisted owned close to its exact named source and supported target.
pub(crate) fn check_admission(
    manifest: &crate::Manifest,
    function: &crate::semantic_identity::SemanticFunction,
) -> Result<()> {
    if function.canonical_body["body"]["kind"] == "file_close"
        && (manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux")
            || function.named_text.is_none())
    {
        return Err(invalid(
            "functions: owned File close requires exact named Linux x86-64 source",
        ));
    }
    Ok(())
}

/// Require the published operation's exact interface, syscall import and single obligation.
pub(crate) fn check_archive(
    package: &crate::Package,
    implementation: &str,
    close: &PackageCall,
) -> Result<()> {
    let pinned = package.tables["imports"].values().any(|row| {
        row["library"] == close.package_slot
            && row["type"] == "native_package"
            && row["version"].is_string()
    });
    let bound = package.tables["bindings"].values().any(|row| {
        row["impl_hash"] == implementation
            && row["arch"] == "x86_64"
            && row["os"] == "linux"
            && row["interface_hash"]
                .as_str()
                .and_then(|key| package.tables["interfaces"].get(key))
                .is_some_and(|interface| interface["name"] == "stdlib.io.close")
    });
    let mut edges = package.tables["verification_obligations"]
        .values()
        .filter(|edge| {
            edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == implementation
        });
    if !pinned
        || !bound
        || !edges.next().is_some_and(|edge| {
            edge["caller_required_contract_hash"] == close.required_contract_hash
        })
        || edges.next().is_some()
    {
        return Err(invalid("owned close archive requires its Linux binding, exact syscall import and single call obligation"));
    }
    Ok(())
}

/// Check the complete named release, consume-before-return shape and exact error arms.
pub(crate) fn project_source(
    signature: &Value,
    source: &str,
    close: &PackageCall,
) -> Result<(String, Value)> {
    let (record, error) =
        prototype(signature).ok_or_else(|| invalid("expected the owned File close prototype"))?;
    let ast = body(record, error, close)?;
    let error = format_ident!("Constant_{error}");
    let arms = ERRNO.iter().map(|(values, variant)| {
        let magnitudes = values.iter().map(|value| {
            LitInt::new(
                &format!("{}i64", value.unsigned_abs()),
                proc_macro2::Span::call_site(),
            )
        });
        let variant = format_ident!("{variant}");
        quote::quote!(#(-#magnitudes)|* => #error::#variant,)
    });
    let expected: Block = parse_quote!({
        let mut file = file;
        let status = resource::release(&mut file, |fd| unsafe { syscalls::close(fd) });
        if status < 0i64 {
            return Err(match status {
                #(#arms)*
                _ => #error::Other,
            });
        }
        Ok(())
    });
    let source: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid named explicit File close"))?;
    let canonical = expected.to_token_stream().to_string();
    if source.to_token_stream().to_string() != canonical {
        return Err(invalid(
            "named explicit File close changed the release or its error outcomes",
        ));
    }
    Ok((canonical, ast))
}
