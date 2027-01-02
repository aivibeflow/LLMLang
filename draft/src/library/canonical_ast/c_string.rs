//! Checked conversion from a byte slice to an owned C string.

use super::{PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const ARGUMENT: &str = "ByteSlice";
pub(crate) const RESULT: &str = "CStringResult";

/// Return the qualified provider path only. Each caller checks the entire
/// expression against its operation, including all arguments and control flow.
pub(super) fn provider_path(expr: &syn::Expr) -> Option<&syn::Path> {
    let syn::Expr::Call(call) = expr else { return None };
    let syn::Expr::Path(path) = call.func.as_ref() else { return None };
    crate::named_function_text::plain_qualified_call(path)?;
    Some(&path.path)
}

pub(super) fn guarded_provider(stmt: &syn::Stmt) -> Option<&syn::Path> {
    let syn::Stmt::Expr(syn::Expr::If(branch), _) = stmt else { return None };
    let syn::Expr::Unary(test) = branch.cond.as_ref() else { return None };
    provider_path(&test.expr)
}

/// Authored scan and copy paths, in call order. The terminating byte must
/// be copied by the same provider as the payload (checked by check_source).
pub fn providers(block: &Block) -> Option<(&syn::Path, &syn::Path)> {
    let syn::Stmt::Local(scan) = block.stmts.get(1)? else { return None };
    Some((provider_path(&scan.init.as_ref()?.expr)?, guarded_provider(block.stmts.get(2)?)?))
}

/// Recover the sole qualified nullary call from an ownership template.
/// The caller still checks the full control flow, arguments and retained
/// requirement. Linking verifies the selected abort implementation.
pub fn abort_path(block: &Block) -> Option<syn::Path> {
    use syn::visit_mut::{self, VisitMut};
    #[derive(Default)]
    struct Calls(std::collections::BTreeMap<String, syn::Path>);
    impl VisitMut for Calls {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if call.args.is_empty() {
                if let syn::Expr::Path(path) = call.func.as_ref() {
                    if let Some(name) = crate::named_function_text::plain_qualified_call(path) {
                        self.0.insert(name, path.path.clone());
                    }
                }
            }
            visit_mut::visit_expr_call_mut(self, call);
        }
    }
    let mut calls = Calls::default();
    calls.visit_block_mut(&mut block.clone());
    if calls.0.len() != 1 { return None; }
    calls.0.into_values().next()
}

pub fn abort_name(block: &Block) -> Result<String> {
    let path = abort_path(block).ok_or_else(|| invalid("missing or ambiguous abort call"))?;
    Ok(path.segments.iter().map(|s| s.ident.to_string()).collect::<Vec<_>>().join("."))
}

pub(crate) fn match_abort(block: &Block, trap: &PackageCall) -> Result<()> {
    if abort_name(block)? != trap.qualified_interface {
        return Err(invalid("abort path differs from its retained interface"));
    }
    Ok(())
}

/// Check allocation, call order, ownership transfer and both trap branches.
pub(crate) fn check_source(source: &str, signature: &crate::FunctionSignature) -> Result<String> {
    let parsed: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid named C-string conversion"))?;
    let parameter = signature.typed["parameters"][0]["name"].as_str()
        .ok_or_else(|| invalid("missing conversion parameter"))?;
    check_flow(&parsed, parameter, &parse_quote!(1), &parse_quote!(0u8), &parse_quote!(0u8), None)
}

/// Verify the same lexical data flow for admission and obligation generation.
/// Admission supplies the supported constants. The verifier supplies the
/// actual integer literals so changed values remain visible to the solver.
/// An offset, when present, must be added to the matched scan result.
pub fn check_flow(
    parsed: &Block, parameter: &str, extra: &syn::LitInt, needle: &syn::LitInt,
    terminator: &syn::LitInt, offset: Option<&syn::LitInt>,
) -> Result<String> {
    let (scan, append) = providers(parsed)
        .ok_or_else(|| invalid("expected qualified C-string providers"))?;
    let abort = abort_path(parsed).ok_or_else(|| invalid("missing C-string abort path"))?;
    let index: syn::Expr = match offset {
        Some(delta) => parse_quote!(position + #delta),
        None => parse_quote!(position),
    };
    let expected: Block = parse_quote!({
        let mut buffer: Allocation<U8> = allocation::values(slice::len(input) + #extra);
        let nul_position = #scan(input, #needle);
        if !#append(&mut buffer, input) {
            #abort();
        }
        match nul_position {
            Some(position) => c_string::nul_error(buffer, #index),
            None => {
                if !#append(&mut buffer, &[#terminator]) {
                    #abort();
                }
                c_string::from_terminated(buffer)
            }
        }
    });
    super::lexical::matched_names(parsed, &expected, &[parameter], &["input"]).ok_or_else(|| {
        invalid("named C-string conversion changed its allocation, calls or outcomes")
    })
}

/// Only an ordinary monomorphic conversion takes a single shared byte slice.
pub fn is_signature(signature: &crate::FunctionSignature) -> bool {
    let typed = &signature.typed;
    typed.as_object().is_some_and(|fields| fields.len() == 2)
        && typed["result"] == RESULT
        && matches!(typed["parameters"].as_array().map(Vec::as_slice),
            Some([input]) if input["type"] == ARGUMENT && input["name"].is_string())
        && crate::function_signature_text(typed).is_ok()
}

/// Classify retained text without imposing a parameter spelling on the wire.
pub(crate) fn prototype(text: &str) -> Option<crate::FunctionSignature> {
    if !text.ends_with(RESULT) { return None }
    let signature = crate::parse_function_signature(&super::file_acquisition::manifest(), text).ok()?;
    is_signature(&signature).then_some(signature)
}

/// Keep both local implementations and the builtin package requirement in the active body.
pub fn active_body(
    scan: super::DirectCall,
    append: super::DirectCall,
    trap: PackageCall,
) -> Result<Value> {
    scan.validate()?;
    append.validate()?;
    super::vector_clone_body(trap.clone())?;
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "checked_c_string",
            "parameters": ["Sequence<U8>"],
            "result": "CStringResult",
            "capacity": {"input_length": 0, "extra_bytes": 1},
            "scan": {"kind": "interface_call", "reference": scan, "needle": 0, "position": "first"},
            "copy": {"kind": "interface_call", "reference": append, "input": 0},
            "on_append_failure": {"kind": "package_call", "reference": trap},
            "outcomes": [
                {"kind": "nul_error", "input": "original_bytes", "position": "first_match"},
                {"kind": "terminated", "append": [0], "move": "allocation"}
            ],
        },
    }))
}

/// Rebuild the active body before accepting its closed shape and retained references.
pub(super) fn canonical_active_body(ast: &Value) -> Result<Value> {
    let node = &ast["body"];
    let canonical = active_body(
        serde_json::from_value(node["scan"]["reference"].clone())?,
        serde_json::from_value(node["copy"]["reference"].clone())?,
        serde_json::from_value(node["on_append_failure"]["reference"].clone())?,
    )?;
    if canonical != *ast {
        return Err(invalid("noncanonical checked C-string body"));
    }
    Ok(canonical)
}

/// Describe both exact local provider surfaces for named-source replay.
pub fn provider_signatures() -> [super::RecordCallSignature; 2] {
    use super::{BodyType, BorrowRole, OwnerBorrow, OwnerKind, RecordCallSignature, ScalarType};
    let byte_slice = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        role: BorrowRole::Shared,
    };
    [
        RecordCallSignature {
            parameters: vec![byte_slice.clone(), BodyType::Scalar(ScalarType::U8)],
            result: BodyType::Option(Box::new(BodyType::Scalar(ScalarType::Usize))),
        },
        RecordCallSignature {
            parameters: vec![
                BodyType::Owner {
                    kind: OwnerKind::Allocation,
                    borrow: OwnerBorrow::Exclusive,
                    element: Box::new(BodyType::Scalar(ScalarType::U8)),
                },
                byte_slice,
            ],
            result: BodyType::Scalar(ScalarType::Bool),
        },
    ]
}

#[test]
fn c_string_replays_both_copies_through_the_authored_provider() {
    let source = r#"{
        let mut buffer: Allocation<U8> = allocation::values(slice::len(input) + 1);
        let nul_position = bytes::scan::zero(input, 0u8);
        if !bytes::copy(&mut buffer, input) { builtin::trap(); }
        match nul_position {
            Some(position) => c_string::nul_error(buffer, position),
            None => {
                if !bytes::copy(&mut buffer, &[0u8]) { builtin::trap(); }
                c_string::from_terminated(buffer)
            }
        }
    }"#;
    let signature = prototype("(input: ByteSlice) -> CStringResult").unwrap();
    let renamed = prototype("(octets: ByteSlice) -> CStringResult").unwrap();
    let alternate = source.replace("input", "octets");
    assert!(check_source(&alternate, &renamed).is_ok());
    assert!(check_source(source, &renamed).is_err());
    assert!(check_source(&alternate.replacen("octets", "input", 1), &renamed).is_err());
    let captured = prototype("(buffer: ByteSlice) -> CStringResult").unwrap();
    assert!(check_source(&source.replace("input", "buffer"), &captured).is_err());
    let text = check_source(source, &signature).unwrap();
    let compact = text.replace(' ', "");
    assert!(compact.contains("bytes::scan::zero"));
    assert_eq!(compact.matches("bytes::copy").count(), 2);
    assert_eq!(check_source(&text, &signature).unwrap(), text);
    for changed in [
        source.replacen("bytes::copy", "other::copy", 1),
        source.replace("bytes::copy", "copy"),
        source.replace("bytes::copy", "bytes::copy::<U8>"),
        source.replace("input, 0u8", "input, 1u8"),
    ] {
        assert!(check_source(&changed, &signature).is_err());
    }
}
