//! Closed typed source for mode three's caller-owned projection.

use super::{
    byte_renderer_source::reserved::MAX_ADDITIONAL, ordinary_run_frame as frame, DirectCall, PackageCall,
    AST_ENCODING_VERSION,
};
use crate::{invalid, Result};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub const KIND: &str = "ordinary_project_helper";
pub const SIGNATURE: &str = r#"(frame: ByteSlice, implementation: ByteSlice, contract: ByteSlice, output: "&mut Allocation<U8>") -> U8"#;
/// Literal inputs to the prefix test and the two constant appends.
/// Only a full lexical replay can establish their roles in the program.
#[derive(Debug, PartialEq)]
pub struct LiteralSpans {
    pub prefix: Vec<u8>,
    pub replacement: Vec<u8>,
    pub separator: Vec<u8>,
    pub fixed: u64,
}

impl LiteralSpans {
    fn new(prefix: Vec<u8>, replacement: Vec<u8>, separator: Vec<u8>) -> Result<Self> {
        let fixed = (replacement.len() as u64).checked_add(separator.len() as u64)
            .ok_or_else(|| invalid("literal span overflow"))?;
        Ok(Self { prefix, replacement, separator, fixed })
    }

    fn from_source(block: &Block) -> Result<Self> {
        use syn::visit_mut::VisitMut;
        #[derive(Default)]
        struct Inputs(Vec<Vec<u8>>);
        impl VisitMut for Inputs {
            fn visit_lit_byte_str_mut(&mut self, literal: &mut syn::LitByteStr) {
                self.0.push(literal.value());
            }
        }
        let mut inputs = Inputs::default();
        inputs.visit_block_mut(&mut block.clone());
        let [prefix, replacement, separator] = inputs.0.try_into()
            .map_err(|_| invalid("expected prefix and two literal writes"))?;
        Self::new(prefix, replacement, separator)
    }

    fn decode(body: &Value) -> Result<Self> {
        let prefix = serde_json::from_value(body["original_prefix"].clone())?;
        let (replacement, _, separator, _, _): (Vec<u8>, String, Vec<u8>, String, String) =
            serde_json::from_value(body["writes"].clone())?;
        let spans = Self::new(prefix, replacement, separator)?;
        if body["preflight"]["fixed_bytes"] != spans.fixed {
            return Err(invalid("literal spans disagree with capacity preflight"));
        }
        Ok(spans)
    }

    pub fn checked(ast: &Value) -> Result<Self> {
        Ok(operands(ast)?.1)
    }
}

fn body(append: &PackageCall, calls: &[DirectCall; 2], spans: &LiteralSpans) -> Result<Value> {
    super::PackageCallSignature::bounded_byte_append(append)?;
    let [validator, renderer] = calls;
    Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": KIND,
        "parameters": ["shared_frame", "shared_implementation", "shared_contract", "exclusive_output"],
        "result": "U8",
        "validator": {"kind": "direct_call", "reference": validator},
        "scratch": {"capacity": MAX_ADDITIONAL, "denial": 2, "render_error": "forward"},
        "renderer": {"kind": "direct_call", "reference": renderer},
        "original_prefix": spans.prefix,
        "append": {"kind": "package_call", "reference": append},
        "preflight": {"fixed_bytes": spans.fixed, "subtract_in_order": ["implementation", "contract", "suffix"]},
        "writes": [spans.replacement, "implementation", spans.separator, "contract", "suffix"],
        "statuses": {"malformed": 1, "insufficient_capacity": 2, "success": 0}
    }}))
}

pub fn requirement(ast: &Value) -> Result<PackageCall> {
    Ok(operands(ast)?.0)
}

fn operands(ast: &Value) -> Result<(PackageCall, LiteralSpans)> {
    let spans = LiteralSpans::decode(&ast["body"])?;
    let append = serde_json::from_value(ast["body"]["append"]["reference"].clone())?;
    if body(&append, &frame::dispatch(ast)?, &spans)? != *ast {
        return Err(invalid("noncanonical ordinary project_helper"));
    }
    Ok((append, spans))
}

pub(crate) fn project(source: &str, append: &PackageCall, calls: &[DirectCall; 2]) -> Result<(String, Value)> {
    let (named, _, spans) = replay(source, &append.qualified_interface)?;
    Ok((named, body(append, calls, &spans)?))
}

/// Compare the named source by lexical binding. The inverse Rust check
/// still requires the literal lowering of the checked operation.
pub fn checked_source(source: &str, append_interface: &str) -> Result<(String, Block)> {
    let (named, block, _) = replay(source, append_interface)?;
    Ok((named, block))
}

fn replay(source: &str, append_interface: &str) -> Result<(String, Block, LiteralSpans)> {
    let source: Block = syn::parse_str(source).map_err(|error| invalid(error.to_string()))?;
    let spans = LiteralSpans::from_source(&source)?;
    let size = proc_macro2::Literal::u64_unsuffixed(MAX_ADDITIONAL);
    let fixed = proc_macro2::Literal::u64_unsuffixed(spans.fixed);
    let prefix = proc_macro2::Literal::byte_string(&spans.prefix);
    let replacement = proc_macro2::Literal::byte_string(&spans.replacement);
    let path: syn::Path = syn::parse_str(&append_interface.replace('.', "::"))
        .map_err(|_| invalid("invalid bounded append path"))?;
    let separator = proc_macro2::Literal::byte_string(&spans.separator);
    let [guard, render] = frame::dispatch_paths(&source)?.each_ref().map(|name| frame::slot_path(name));
    let (guard, render) = (guard?, render?);
    let expected: Block = parse_quote!({
        let no_callee = 255_u8;
        if !#guard(frame, no_callee) { return 1; }
        let reservation: Option<Allocation<U8>> = allocation::try_values(#size);
        let destination = match reservation { Some(owner) => owner, None => return 2 };
        let rendered = match #render(frame, false, no_callee, destination) {
            Ok(owner) => owner, Err(status) => return status,
        };
        let source = allocation::into_values(rendered);
        let prefix = #prefix;
        let width = slice::len(prefix);
        if slice::len(&source[..]) <= width || &source[..width] != prefix { return 1; }
        let suffix = &source[width..];
        let mut remaining = allocation::capacity(output) - allocation::len(output);
        if remaining < #fixed { return 2; }
        remaining -= #fixed;
        if slice::len(implementation) > remaining { return 2; }
        remaining -= slice::len(implementation);
        if slice::len(contract) > remaining { return 2; }
        remaining -= slice::len(contract);
        if slice::len(suffix) > remaining { return 2; }
        if !#path(output, #replacement) { return 2; }
        if !#path(output, implementation) { return 2; }
        if !#path(output, #separator) { return 2; }
        if !#path(output, contract) { return 2; }
        if !#path(output, suffix) { return 2; }
        0
    });
    let named = super::lexical::matched_text(&source, &expected).ok_or_else(|| {
        invalid("ordinary project_helper changed its checked reserve, capacity or prefix rewrite")
    })?;
    Ok((named, expected, spans))
}

#[test]
fn literal_span_decoding_checks_total_and_byte_domain() {
    let mut body = json!({
        "original_prefix": [0, 255],
        "writes": [[42], "a", [128, 13, 10], "b", "tail"],
        "preflight": {"fixed_bytes": 4}
    });
    let spans = LiteralSpans::decode(&body).unwrap();
    assert_eq!(spans.prefix, [0, 255]);
    assert_eq!(spans.replacement, [42]);
    assert_eq!(spans.separator, [128, 13, 10]);
    assert_eq!(spans.fixed, 4);
    body["preflight"]["fixed_bytes"] = json!(2);
    assert!(LiteralSpans::decode(&body).is_err());
    body["preflight"]["fixed_bytes"] = json!(4);
    body["writes"][2][0] = json!(256);
    assert!(LiteralSpans::decode(&body).is_err());
}

#[test]
fn authored_literals_control_projection_and_capacity() -> Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/bootstrap_rust_compiller");
    let package = crate::load(&root, crate::SUPPORTED_LANGUAGE_VERSIONS, Default::default())?;
    let row = package.tables["functions"].values()
        .find(|row| row["canonical_body"]["body"]["kind"] == KIND).unwrap();
    let ast = &row["canonical_body"];
    let source = row["named_text"]["text"].as_str().unwrap();
    let append = requirement(ast)?;
    let calls = frame::dispatch(ast)?;
    assert_eq!(project(source, &append, &calls)?.1, *ast);
    let changed = source.replace(r#"b"pub fn scalar""#, r#"b"header""#)
        .replace(r#"b"fn pinned_""#, r#"b"wire""#)
        .replace(r#"b"_""#, r#"b"::""#);
    assert!(project(&changed, &append, &calls).is_err());
    let revised = changed.replace("11", "6");
    let (named, value) = project(&revised, &append, &calls)?;
    let spans = LiteralSpans::checked(&value)?;
    assert_eq!(spans.prefix, b"header");
    assert_eq!(spans.replacement, b"wire");
    assert_eq!(spans.separator, b"::");
    assert_eq!(spans.fixed, 6);
    assert_eq!(project(&named, &append, &calls)?.1, value);
    assert_ne!(super::encode_body(&value)?, super::encode_body(ast)?);
    let mut stale = value.clone();
    stale["body"]["preflight"]["fixed_bytes"] = json!(11);
    assert!(requirement(&stale).is_err());
    let mut swapped = value;
    swapped["body"]["writes"].as_array_mut().unwrap().swap(1, 3);
    assert!(requirement(&swapped).is_err());
    Ok(())
}
