//! Exact source wrappers for the hosted Apple Silicon descriptor boundary.

use super::{native, validation, Package, Result};
use serde_json::Value;
use quote::format_ident;
use syn::parse_quote;

// The operation's signature and body must both match. The namespace check in
// check_builtin_access prevents another package from naming these primitives.
pub(super) const PACKAGE: &str = "darwin_io";
const PREFIX: &str = "builtin__darwin_io_";

pub(super) fn is_primitive(name: &str) -> bool {
    name.starts_with(PREFIX)
}

pub(super) fn wrapper(package: &Package, row: &Value) -> Result<Option<&'static str>> {
    let Some(body) = row["canonical_body"].as_str() else { return Ok(None) };
    if super::builtin::find_builtin(body, is_primitive)?.is_none() {
        return Ok(None);
    }
    let typed = package.function_signature(row).map_err(validation)?.typed;
    for (operation, parameters, arguments) in [
        ("open", "path: ByteSlice, flags: I32", "path, flags"),
        ("stream", "fd: I32", "fd"),
        ("read", "fd: I32, dst: \"&mut [U8]\"", "fd, dst"),
        ("write", "fd: I32, src: \"&[U8]\"", "fd, src"),
        ("seek", "fd: I32, offset: I64, origin: I32", "fd, offset, origin"),
        ("close", "fd: I32", "fd"),
    ] {
        if body != format!("{{ {PREFIX}{operation}({arguments}) }}") {
            continue;
        }
        let expected = llmlang_spg::parse_function_signature(
            &package.manifest, &format!("unsafe ({parameters}) -> AbiResult"),
        ).map_err(validation)?;
        if typed == expected.typed
            && package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            && llmlang_spg::target_scope(row).map_err(validation)? == native::MACOS_AARCH64
        {
            return Ok(Some(operation));
        }
    }
    Err(validation("expected an exact Darwin I/O primitive signature, body and target"))
}

pub(super) fn lower(package: &Package, row: &Value, operation: &str) -> Result<syn::Block> {
    let signature = package.function_signature(row).map_err(validation)?.typed;
    let names = signature["parameters"].as_array().expect("validated parameters").iter()
        .map(|parameter| format_ident!("{}", parameter["name"].as_str().expect("validated name")));
    let operation = format_ident!("{operation}");
    Ok(parse_quote!({ unsafe { llmlang_darwin_io::#operation(#(#names),*) } }))
}
