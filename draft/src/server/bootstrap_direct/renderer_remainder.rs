//! Test-only correspondence for the pinned archived renderer's remainder indices.
//! The surrounding typed body and emitted Rust are compared by the parent test.
//! The check makes no claim about high digits, loops or renderer admission.

use super::{validation, Result};
use llmlang_spg::canonical_ast::{
    AstEnvelope, Expression, ScalarBody, Statement, AST_ENCODING_VERSION,
};
use quote::{format_ident, quote, ToTokens};
use serde_json::Value;
use std::{fs, process::Command};
use syn::{
    visit_mut::VisitMut, BinOp, Expr, ExprBinary, ExprIndex, Ident, ItemFn, Lit, Pat, Stmt, Type,
};

const ARCHIVED_BODY: &str = "719388ae866ca3ad6b6f1762fa4d3eb865b6c4d0b87b4a3bbeac0b1bc9d77953";
const ALPHABET: &[u8; 16] = b"0123456789abcdef";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Width {
    Byte,
    Size,
}

/// Count every remainder, requiring each to be a direct index into the same
/// immutable alphabet, with byte widening after the operation.
fn typed_sites(body: &ScalarBody) -> Result<Value> {
    body.validate().map_err(validation)?;
    let Some(Statement::Let {
        id,
        initializer: Expression::ByteString { length: 16, bytes },
        ..
    }) = body.statements.first()
    else {
        return Err(validation("missing renderer's typed alphabet"));
    };
    if bytes.as_slice() != ALPHABET {
        return Err(validation("changed renderer's typed alphabet"));
    }
    let value = serde_json::to_value(body)?;
    let mut sites = Vec::new();
    let mut total = 0;
    typed_nodes(&value, *id, &mut total, &mut sites)?;
    if total != 12
        || sites.len() != total
        || sites.iter().filter(|site| **site == Width::Byte).count() != 3
    {
        return Err(validation(
            "expected three byte and nine size remainder indices",
        ));
    }
    if body.body_hash().map_err(validation)? != ARCHIVED_BODY {
        return Err(validation(
            "remainder comparison requires the exact archived renderer body",
        ));
    }
    Ok(value)
}

fn is_remainder(value: &Value) -> bool {
    value["kind"] == "checked_arithmetic" && value["operator"] == "remainder"
}

fn typed_nodes(
    value: &Value,
    alphabet: u32,
    total: &mut usize,
    sites: &mut Vec<Width>,
) -> Result<()> {
    match value {
        Value::Object(fields) => {
            *total += usize::from(is_remainder(value));
            if value["kind"] == "index"
                && value["base"]["kind"] == "binding"
                && value["base"]["id"] == alphabet
            {
                let index = &value["index"];
                let operand = &index["operand"];
                let remainder = if is_remainder(index) {
                    Some((index, Width::Size, "usize"))
                } else if is_remainder(operand) {
                    if index["kind"] != "integer_conversion"
                        || index["mode"] != "proof"
                        || index["source"] != "u8"
                        || index["target"] != "usize"
                    {
                        return Err(validation(
                            "byte remainder must precede its exact proof widening",
                        ));
                    }
                    Some((operand, Width::Byte, "u8"))
                } else {
                    None
                };
                if let Some((arithmetic, width, ty)) = remainder {
                    let divisor = &arithmetic["right"];
                    if divisor["kind"] != "integer"
                        || divisor["ty"] != ty
                        || divisor["value"] != "16"
                    {
                        return Err(validation(
                            "renderer remainder requires the same-width literal sixteen",
                        ));
                    }
                    sites.push(width);
                }
            }
            for child in fields.values() {
                typed_nodes(child, alphabet, total, sites)?;
            }
        }
        Value::Array(items) => {
            for child in items {
                typed_nodes(child, alphabet, total, sites)?;
            }
        }
        _ => {}
    }
    Ok(())
}

struct NativeSite {
    expression: ExprIndex,
    parameter: Ident,
    width: Width,
    divide_first: bool,
}

#[derive(Default)]
struct NativeIndices {
    total: usize,
    indices: Vec<ExprIndex>,
}

impl VisitMut for NativeIndices {
    fn visit_expr_binary_mut(&mut self, binary: &mut ExprBinary) {
        self.total += usize::from(matches!(binary.op, BinOp::Rem(_)));
        syn::visit_mut::visit_expr_binary_mut(self, binary);
    }

    fn visit_expr_index_mut(&mut self, index: &mut ExprIndex) {
        if matches!(term(&index.expr), Expr::Path(path) if path.path.is_ident("hex")) {
            self.indices.push(index.clone());
        }
        syn::visit_mut::visit_expr_index_mut(self, index);
    }
}

fn term(mut expression: &Expr) -> &Expr {
    while let Expr::Paren(paren) = expression {
        expression = &paren.expr;
    }
    expression
}

fn sixteen(expression: &Expr) -> bool {
    matches!(term(expression), Expr::Lit(value)
        if value.attrs.is_empty() && matches!(&value.lit, Lit::Int(n) if n.to_string() == "16"))
}

fn native_site(index: ExprIndex) -> Result<Option<NativeSite>> {
    let (value, cast) = match term(&index.index) {
        Expr::Cast(cast) => (term(&cast.expr), Some(cast)),
        value => (value, None),
    };
    let Expr::Binary(remainder) = value else {
        return Ok(None);
    };
    if !matches!(remainder.op, BinOp::Rem(_)) {
        return Ok(None);
    }
    if !remainder.attrs.is_empty() || !sixteen(&remainder.right) {
        return Err(validation(
            "emitted remainder changed its positive literal divisor",
        ));
    }
    let width = if let Some(cast) = cast {
        if !cast.attrs.is_empty()
            || !matches!(cast.ty.as_ref(), Type::Path(path)
            if path.qself.is_none() && path.path.is_ident("Usize"))
        {
            return Err(validation("emitted byte remainder changed its result cast"));
        }
        Width::Byte
    } else {
        Width::Size
    };
    let (dividend, divide_first) = match term(&remainder.left) {
        Expr::Binary(divide)
            if matches!(divide.op, BinOp::Div(_))
                && divide.attrs.is_empty()
                && sixteen(&divide.right) =>
        {
            (term(&divide.left), true)
        }
        operand => (operand, false),
    };
    let Expr::Path(path) = dividend else {
        return Err(validation("emitted remainder changed its dividend"));
    };
    let parameter = path
        .path
        .get_ident()
        .filter(|_| path.qself.is_none() && path.attrs.is_empty())
        .ok_or_else(|| validation("emitted remainder changed its dividend binding"))?
        .clone();
    Ok(Some(NativeSite {
        expression: index,
        parameter,
        width,
        divide_first,
    }))
}

fn native_sites(item: &ItemFn) -> Result<Vec<NativeSite>> {
    const EXPECTED: [(&str, Width, bool); 12] = [
        ("first", Width::Byte, false),
        ("second", Width::Byte, false),
        ("value", Width::Size, false),
        ("index", Width::Size, false),
        ("byte", Width::Size, false),
        ("length", Width::Size, true),
        ("length", Width::Size, false),
        ("first", Width::Byte, false),
        ("step_index", Width::Size, false),
        ("operand", Width::Size, false),
        ("third", Width::Size, false),
        ("last", Width::Size, false),
    ];
    let Some(Stmt::Local(alphabet)) = item.block.stmts.first() else {
        return Err(validation("missing emitted renderer alphabet"));
    };
    if !matches!(&alphabet.pat, Pat::Ident(binding) if binding.ident == "hex" && binding.mutability.is_none())
        || !matches!(alphabet.init.as_ref().map(|init| term(&init.expr)), Some(Expr::Lit(value))
            if matches!(&value.lit, Lit::ByteStr(bytes) if bytes.value().as_slice() == ALPHABET))
    {
        return Err(validation("changed emitted renderer alphabet"));
    }
    let mut indices = NativeIndices::default();
    indices.visit_block_mut(&mut item.block.as_ref().clone());
    let mut sites = Vec::new();
    for index in indices.indices {
        if let Some(site) = native_site(index)? {
            sites.push(site);
        }
    }
    if indices.total != EXPECTED.len()
        || sites.len() != indices.total
        || sites
            .iter()
            .zip(EXPECTED)
            .any(|(site, (name, width, divided))| {
                site.parameter != name || site.width != width || site.divide_first != divided
            })
    {
        return Err(validation(
            "emitted renderer remainder sites differ from exact provenance",
        ));
    }
    Ok(sites)
}

/// Exercise the actual selected Rust subexpressions on both optimization
/// levels. Digit extraction is checked against shifts/masks, including every
/// low byte at the high end of the target size range. These are observations
/// alongside the bound implied by the unsigned same-width divisor 16.
fn observe(sites: &[NativeSite]) -> Result<()> {
    let mut functions = Vec::new();
    let mut checks = Vec::new();
    for (index, site) in sites.iter().enumerate() {
        let name = format_ident!("remainder_index_{index}");
        let expression = &site.expression;
        let parameter = &site.parameter;
        let ty = match site.width {
            Width::Byte => quote!(u8),
            Width::Size => quote!(Usize),
        };
        functions.push(quote! {
            fn #name(#parameter: #ty) -> u8 {
                let hex = b"0123456789abcdef";
                #expression
            }
        });
        let shift = if site.divide_first { 4u32 } else { 0u32 };
        checks.push(match site.width {
            Width::Byte => quote! {
                for value in 0..=u8::MAX {
                    assert_eq!(#name(value), alphabet[usize::from(value & 15)]);
                }
            },
            Width::Size => quote! {
                for base in [0, 256, 1 << 32, 1 << 63, usize::MAX - 255] {
                    for low in 0..=255 {
                        let value = base + low;
                        let expected_index = (value >> #shift) & 15;
                        assert_eq!(#name(value), alphabet[expected_index]);
                    }
                }
            },
        });
    }
    let driver = quote! {
        type Usize = usize;
        #(#functions)*
        fn main() {
            assert_eq!(usize::BITS, 64);
            let alphabet = b"0123456789abcdef";
            #(#checks)*
        }
    };
    let work = tempfile::tempdir()?;
    let source = work.path().join("renderer_remainders.rs");
    let executable = work.path().join("renderer_remainders");
    fs::write(&source, driver.to_string())?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for level in ["opt-level=0", "opt-level=3"] {
        let compiled = Command::new(&rustc)
            .args([
                "--edition=2021",
                "--target",
                "x86_64-unknown-linux-gnu",
                "-C",
                level,
                "-C",
                "overflow-checks=yes",
            ])
            .arg(&source)
            .arg("-o")
            .arg(&executable)
            .output()?;
        if !compiled.status.success() {
            return Err(validation(format!(
                "{level}: renderer remainder driver did not compile: {}",
                String::from_utf8_lossy(&compiled.stderr),
            )));
        }
        let run = Command::new(&executable).output()?;
        if !run.status.success() {
            return Err(validation(format!(
                "{level}: renderer remainder oracle differed: {}",
                String::from_utf8_lossy(&run.stderr),
            )));
        }
    }
    Ok(())
}

fn change_first_divisor(value: &mut Value, replacement: &Value) -> bool {
    if is_remainder(value) && value["right"]["ty"] == "u8" {
        value["right"] = replacement.clone();
        return true;
    }
    match value {
        Value::Object(fields) => fields
            .values_mut()
            .any(|child| change_first_divisor(child, replacement)),
        Value::Array(items) => items
            .iter_mut()
            .any(|child| change_first_divisor(child, replacement)),
        _ => false,
    }
}

/// Check only the renderer remainder prerequisites and leave storage gates in force.
pub(super) fn check(body: &ScalarBody, item: &ItemFn) -> Result<()> {
    let typed = typed_sites(body)?;
    let native = native_sites(item)?;
    for (ty, value) in [("u8", "15"), ("u8", "0"), ("usize", "16"), ("i32", "16")] {
        let mut mutated = typed.clone();
        assert!(change_first_divisor(
            &mut mutated,
            &serde_json::json!({"kind":"integer", "ty":ty,"value":value})
        ));
        let changed: ScalarBody = serde_json::from_value(mutated)?;
        assert!(typed_sites(&changed).is_err());
    }
    let original = item.to_token_stream().to_string();
    for (before, after) in [
        ("% 16", "% 15"),
        ("% 16", "% 0"),
        ("(first % 16) as Usize", "(first as Usize) % 16"),
        ("% 16", "% 16u8"),
    ] {
        let mutated = original.replacen(before, after, 1);
        assert_ne!(original, mutated);
        let changed = syn::parse_str(&mutated).map_err(validation)?;
        assert!(native_sites(&changed).is_err());
    }

    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let envelope = AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: body.clone(),
    };
    let function = llmlang_spg::semantic_identity::SemanticFunction::new(
        &"aa".repeat(32),
        serde_json::to_value(envelope)?,
        &"bb".repeat(32),
        "x86_64",
        "linux",
    )
    .map_err(validation)?;
    let refused = llmlang_spg::unified_record_proto_json(
        &manifest,
        "functions",
        &function.impl_hash,
        &function.to_row().map_err(validation)?,
    )
    .unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("U8 and USize remainders are comparison-only"),
        "{refused}"
    );
    observe(&native)
}
