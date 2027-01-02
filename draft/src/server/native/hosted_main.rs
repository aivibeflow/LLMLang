//! Emit ordinary hosted startup from an already lowered main body.

use super::{invalid, native_record, validation, Result};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use serde_json::Value;
use syn::{parse_quote, Block, Ident};

pub(super) fn emit(
    signature: &Value,
    body: Block,
    owner: Option<String>,
) -> Result<(native_record::Function, TokenStream, bool)> {
    let params = signature["parameters"].as_array().ok_or_else(|| invalid("missing main signature"))?;
    if signature["result"] != "ExitStatus" {
        return Err(invalid("expected ordinary main with an ADR-032 signature"));
    }
    let (declaration, arguments, requires_std) = match params.as_slice() {
        [] => (quote!(), quote!(), false),
        [param] if param["type"] == "LaunchArgs" => {
            let name: Ident = syn::parse_str(param["name"].as_str().unwrap_or("")).map_err(validation)?;
            (
                quote!(#name: LaunchArgs),
                quote!(std::env::args_os()
                    .skip(1)
                    .map(std::os::unix::ffi::OsStringExt::into_vec)
                    .collect()),
                true,
            )
        }
        _ => return Err(invalid("unsupported ordinary main parameters")),
    };
    let function = native_record::Function {
        owner,
        name: format_ident!("llmlang_main"),
        public: false,
        item: parse_quote!(fn llmlang_main(#declaration) -> ExitStatus #body),
    };
    let wrapper = exit_wrapper(arguments);
    Ok((function, wrapper, requires_std))
}

fn exit_wrapper(arguments: TokenStream) -> TokenStream {
    quote!(fn main() { std::process::exit(llmlang_main(#arguments)); })
}

impl crate::native_static::Plan {
    /// Replay the ordinary hosted no-args wrapper before body emission.
    /// This checks only startup structure, never effects of the host runtime.
    pub(crate) fn scoped_startup(&self, signature: &Value) -> Result<String> {
        if signature != &serde_json::json!({"parameters":[],"result":"ExitStatus"})
            || !self.definitions(true)?.is_empty() {
            return Err(validation("scoped startup requires an ordinary main without static participants"));
        }
        let wrapper = self.startup(&exit_wrapper(TokenStream::new()).to_string(), "main")?;
        let expected = quote!(fn main() { std::process::exit(llmlang_main()); }).to_string();
        if wrapper != expected {
            return Err(validation("unexpected scoped startup participant"));
        }
        Ok(wrapper)
    }
}

#[test]
fn scoped_startup_rejects_arguments_and_other_results() {
    let plan = crate::native_static::Plan::default();
    assert!(plan.scoped_startup(&serde_json::json!({"parameters":[],"result":"ExitStatus"})).is_ok());
    assert!(plan.scoped_startup(&serde_json::json!({"parameters":[],"result":"U64"})).is_err());
    assert!(plan.scoped_startup(&serde_json::json!({"parameters":[{"type":"LaunchArgs"}],"result":"ExitStatus"})).is_err());
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
#[path = "hosted_main_exact_tests.rs"]
mod exact_tests;
