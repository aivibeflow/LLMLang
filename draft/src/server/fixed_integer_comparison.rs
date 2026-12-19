//! U018 comparison of the three shipped generic checked arithmetic bodies.
use super::{
    changes, native,
    native_projection::{lower_leaves, PACKAGES},
    scalar_source, validation, Package, Result,
};
use llmlang_spg::canonical_ast::{fixed_integer_comparison, CheckedArithmetic};
use quote::{format_ident, ToTokens};
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};

const SIGNATURE: &str = "<T>(value: FixedInteger<T>, other: T) -> Option<T>";
// Rebuild these historical preimages with tests/fixed_integer_reference.py.
const ARITHMETIC: [(&str, &str, &str); 3] = [
    ("stdlib.checked_add", "checked_add", "9be45f8588d8ecb92584606d27ebbe67889c993f60211519f4ade9c359ae2f52"),
    ("stdlib.checked_sub", "checked_sub", "615ecdc84a80d8339c3968850e979f59540a0b453df610b46a5df6305681ebbc"),
    ("stdlib.checked_mul", "checked_mul", "c92654325630bde5ef63037e7a0952d77cd6749858708d6373ff8d472dfcc649"),
];

/// Recover the binary operation and ordered parameter slots from source lowering.
fn candidate(source: &str) -> Result<String> {
    let ir = scalar_source::lower_overflow_option(source)?;
    let statement = ir[0].as_array().ok_or_else(|| validation("missing checked arithmetic return"))?;
    let [tag, term] = statement.as_slice() else {
        return Err(validation("expected one checked arithmetic return"));
    };
    let operands = term.as_array().ok_or_else(|| validation("missing checked arithmetic operands"))?;
    let [binary, operator, left, right] = operands.as_slice() else {
        return Err(validation("expected checked binary arithmetic"));
    };
    let operator = match (tag.as_str(), binary.as_str(), operator.as_str()) {
        (Some("return"), Some("bin"), Some("+")) => CheckedArithmetic::Add,
        (Some("return"), Some("bin"), Some("-")) => CheckedArithmetic::Subtract,
        (Some("return"), Some("bin"), Some("*")) => CheckedArithmetic::Multiply,
        _ => return Err(validation("unsupported generic checked arithmetic operator")),
    };
    let binding = |operand: &Value| {
        match operand.as_array().map(Vec::as_slice) {
            Some([tag, name]) if tag == "var" && name == "value" => Ok(0),
            Some([tag, name]) if tag == "var" && name == "other" => Ok(1),
            _ => Err(validation("generic checked arithmetic requires direct argument references")),
        }
    };
    fixed_integer_comparison::body(operator, binding(left)?, binding(right)?)
        .and_then(|body| body.body_hash()).map_err(validation)
}

/// Recognize the exact historical receiver read, operator and overflow branch.
fn historical(file: &syn::File, id: &str, method: &str) -> Result<()> {
    let symbol = native::source_symbol(id);
    let method = format_ident!("{method}");
    let expected: syn::ItemFn = syn::parse_quote! {
        pub fn #symbol<T: LlmlangChecked<Integer = T> + Copy>(value: &impl LlmlangChecked<Integer = T>, other: T) -> Option<T> {
            let value = LlmlangChecked::read_value(value);
            core::result::Result::ok((|| -> Result<_, LlmlangError> {
                return Ok((value).#method(other).ok_or(LlmlangError::ArithmeticOverflow)?);
            })())
        }
    };
    let item = super::framing_projection::emitted(file, symbol)?;
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed generic checked arithmetic emission: {}", item.to_token_stream())));
    }
    Ok(())
}

/// Check the three portable public bindings and their whole canonical bodies.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (exports, output) = lower_leaves("stdlib", package, ("", ""), ARITHMETIC.map(|(name, _, _)| name),
        |_, signature, _| {
            if llmlang_spg::function_signature_text(signature).map_err(validation)? != SIGNATURE {
                return Err(validation("unexpected checked arithmetic generic prototype"));
            }
            Ok(())
        })?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    ARITHMETIC.into_iter().map(|(name, method, expected)| {
        let id = &exports[name];
        let row = &package.tables["functions"][id];
        let provided = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing checked arithmetic contract"))?;
        changes::check_exact_function_contract(package, provided)?;
        let (_, interface) = package.tables["interfaces"].iter().find(|(_, row)| row["name"] == name)
            .ok_or_else(|| validation("missing checked arithmetic interface"))?;
        let public = interface["public_contract_hash"].as_str().ok_or_else(|| validation("missing checked public contract"))?;
        changes::check_exact_function_contract(package, public)?;
        historical(&file, id, method)?;
        let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing checked arithmetic source"))?;
        Ok((id.clone(), (expected.into(), candidate(source)?)))
    }).collect()
}

/// Distinguish ordered operands and unsupported source forms.
#[test]
fn shipped_generic_integer_comparison_keeps_receiver_and_overflow() -> Result<()> {
    let package = super::Server::load_snapshot(&Path::new(PACKAGES).join("stdlib"))?.0.package();
    for (id, (old, new)) in compare(&package)? {
        assert_eq!(old, new, "{id}");
    }
    assert_ne!(candidate("{ return try_arithmetic(value - other); }")?,
        candidate("{ return try_arithmetic(other - value); }")?);
    assert!(candidate("{ return try_arithmetic(value / other); }").is_err());
    assert!(candidate("{ return try_arithmetic(value + 1); }").is_err());
    Ok(())
}
