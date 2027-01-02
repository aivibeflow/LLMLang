//! Verify the signed decimal diagnostic over the selected providers’ exact contracts.

use super::native::Catalog;
use super::sequence_proof::{binding, path_is, proof_provider, unsupported};
use super::{decimal_write, Package, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, BinOp, Block, Expr, Lit, RangeLimits, Stmt, UnOp};

const PREFIX: &[u8] = b"Error: Kernel(Errno(";
const SUFFIX: &[u8] = b"))\n";
const SEGMENTS: [&str; 4] = ["prefix", "sign", "digits", "suffix"];
pub(super) const PREDICATE: &str = "formats_errno_diagnostic(";

fn byte_slice(expr: &Expr) -> Result<Vec<u8>> {
    match expr {
        Expr::Reference(reference)
            if reference.attrs.is_empty() && reference.mutability.is_none() =>
        {
            match reference.expr.as_ref() {
                Expr::Index(index) if index.attrs.is_empty() => {
                    if let (Expr::Lit(bytes), Expr::Range(range)) =
                        (index.expr.as_ref(), index.index.as_ref())
                    {
                        if bytes.attrs.is_empty()
                            && range.attrs.is_empty()
                            && range.start.is_none()
                            && range.end.is_none()
                            && matches!(range.limits, RangeLimits::HalfOpen(_))
                        {
                            if let Lit::ByteStr(bytes) = &bytes.lit {
                                return Ok(bytes.value());
                            }
                        }
                    }
                    Err(unsupported())
                }
                _ => Err(unsupported()),
            }
        }
        _ => Err(unsupported()),
    }
}

fn only_expression(block: &Block) -> Result<&Expr> {
    let [Stmt::Expr(expression, None)] = block.stmts.as_slice() else {
        return Err(unsupported());
    };
    Ok(expression)
}

fn smt_append(operator: &str, terms: &[String]) -> String {
    match terms {
        [term] => term.clone(),
        _ => format!("({operator} {})", terms.join(" ")),
    }
}

fn sequence(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "(as seq.empty (Seq Int))".into();
    }
    let terms = bytes
        .iter()
        .map(|byte| format!("(seq.unit {byte})"))
        .collect::<Vec<_>>();
    smt_append("seq.++", &terms)
}

fn sign_parts(expr: &Expr, argument: &str) -> Result<String> {
    let Expr::If(sign) = expr else {
        return Err(unsupported());
    };
    let Expr::Binary(condition) = sign.cond.as_ref() else {
        return Err(unsupported());
    };
    let Some((_, otherwise)) = &sign.else_branch else {
        return Err(unsupported());
    };
    let Expr::Block(otherwise) = otherwise.as_ref() else {
        return Err(unsupported());
    };
    let Expr::Lit(threshold) = condition.right.as_ref() else {
        return Err(unsupported());
    };
    let Lit::Int(threshold_value) = &threshold.lit else {
        return Err(unsupported());
    };
    if !sign.attrs.is_empty()
        || !condition.attrs.is_empty()
        || !otherwise.attrs.is_empty()
        || otherwise.label.is_some()
        || !path_is(&condition.left, argument)
        || !threshold.attrs.is_empty()
        || !threshold_value.suffix().is_empty()
    {
        return Err(unsupported());
    }
    let comparator = match condition.op {
        BinOp::Lt(_) => "<",
        BinOp::Le(_) => "<=",
        BinOp::Gt(_) => ">",
        BinOp::Ge(_) => ">=",
        BinOp::Eq(_) => "=",
        BinOp::Ne(_) => "distinct",
        _ => return Err(unsupported()),
    };
    let threshold = threshold_value
        .base10_parse::<i64>()
        .map_err(|_| unsupported())?;
    let yes = byte_slice(only_expression(&sign.then_branch)?)?;
    let no = byte_slice(only_expression(&otherwise.block)?)?;
    Ok(format!(
        "(ite ({comparator} errno {threshold}) {} {})",
        sequence(&yes),
        sequence(&no)
    ))
}

fn replace_initializer(statement: &mut Stmt, sentinel: &str) -> Result<Expr> {
    binding(statement, false)?;
    let Stmt::Local(local) = statement else {
        return Err(unsupported());
    };
    let expression = &mut local.init.as_mut().ok_or_else(unsupported)?.expr;
    let sentinel: syn::Ident = syn::parse_str(sentinel).map_err(|_| unsupported())?;
    Ok(*std::mem::replace(
        expression,
        Box::new(parse_quote!(#sentinel)),
    ))
}

fn segment(expr: &Expr) -> Result<&'static str> {
    SEGMENTS
        .into_iter()
        .find(|name| path_is(expr, name))
        .ok_or_else(unsupported)
}

fn measured_segments(expr: &Expr) -> Result<Vec<String>> {
    if let Expr::Binary(binary) = expr {
        if binary.attrs.is_empty() && matches!(binary.op, BinOp::Add(_)) {
            let mut terms = measured_segments(&binary.left)?;
            terms.extend(measured_segments(&binary.right)?);
            return Ok(terms);
        }
    }
    let Expr::Call(call) = expr else {
        return Err(unsupported());
    };
    if super::sequence_proof::direct_callee(call, 1)? != "slice::len" {
        return Err(unsupported());
    }
    Ok(vec![format!("(seq.len {})", segment(&call.args[0])?)])
}

fn append_segment(statement: &mut Stmt) -> Result<String> {
    let Stmt::Expr(Expr::If(branch), None) = statement else {
        return Err(unsupported());
    };
    let Expr::Unary(test) = branch.cond.as_mut() else {
        return Err(unsupported());
    };
    let Expr::Call(call) = test.expr.as_mut() else {
        return Err(unsupported());
    };
    if !matches!(test.op, UnOp::Not(_)) || call.args.len() != 2 {
        return Err(unsupported());
    }
    let name = segment(&call.args[1])?.to_owned();
    call.args[1] = parse_quote!(__segment);
    Ok(name)
}

/// Preserve proof dependency order for the proof cache and for contract selection.
/// The complete skeleton below checks every call operand and requires
/// the same append operation for all four output segments.
fn paths(body: &Block) -> Option<[&syn::Path; 4]> {
    fn initializer(stmt: &Stmt) -> Option<&Expr> {
        let Stmt::Local(local) = stmt else { return None };
        Some(&local.init.as_ref()?.expr)
    }
    fn callee(expr: &Expr) -> Option<&syn::Path> {
        let Expr::Call(call) = expr else { return None };
        let Expr::Path(path) = call.func.as_ref() else { return None };
        llmlang_spg::named_function_text::plain_qualified_call(path)?;
        Some(&path.path)
    }
    let magnitude = initializer(body.stmts.get(3)?)?;
    let trim = initializer(body.stmts.get(5)?)?;
    let Expr::Call(writer) = trim else { return None };
    let Stmt::Expr(Expr::If(branch), None) = body.stmts.get(9)? else { return None };
    let Expr::Unary(test) = branch.cond.as_ref() else { return None };
    Some([callee(magnitude)?, callee(writer.args.get(1)?)?, callee(trim)?, callee(&test.expr)?])
}

pub(super) fn provider_names(source: &str) -> Option<[String; 4]> {
    if source.len() > 4096 { return None; }
    Some(paths(&syn::parse_str(source).ok()?)?.map(super::native::call_spelling))
}

pub(super) fn conditions(source: &str, input: &str) -> Result<String> {
    if source.len() > 4096
        || [
            "prefix",
            "sign",
            "digits",
            "suffix",
            "magnitude",
            "buffer",
            "start",
            "length",
            "output",
        ]
        .contains(&input)
    {
        return Err(unsupported());
    }
    let input_id: syn::Ident = syn::parse_str(input).map_err(|_| unsupported())?;
    let mut body: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let [prefix, suffix, sign, _, _, _, _, length, _, first, second, third, fourth, _] =
        body.stmts.as_mut_slice()
    else {
        return Err(unsupported());
    };
    let prefix = byte_slice(&replace_initializer(prefix, "__prefix")?)?;
    let suffix = byte_slice(&replace_initializer(suffix, "__suffix")?)?;
    let sign = sign_parts(&replace_initializer(sign, "__sign")?, input)?;
    let length = measured_segments(&replace_initializer(length, "__length")?)?;
    let order = [first, second, third, fourth]
        .into_iter()
        .map(append_segment)
        .collect::<Result<Vec<_>>>()?;
    let [abs, construct, write, append] = paths(&body).ok_or_else(unsupported)?;
    let abort = llmlang_spg::canonical_ast::c_string::abort_path(&body).ok_or_else(unsupported)?;
    let skeleton: Block = parse_quote!({
        let prefix = __prefix;
        let suffix = __suffix;
        let sign = __sign;
        let magnitude = #abs(#input_id as I64);
        let mut buffer = [0u8; 20];
        let start = #write(&mut buffer, #construct(magnitude));
        let digits = &buffer[start..];
        let length = __length;
        let mut output: Allocation<U8> = allocation::values(length);
        if !#append(&mut output, __segment) { #abort(); }
        if !#append(&mut output, __segment) { #abort(); }
        if !#append(&mut output, __segment) { #abort(); }
        if !#append(&mut output, __segment) { #abort(); }
        allocation::into_values(output)
    });
    if body.to_token_stream().to_string() != skeleton.to_token_stream().to_string() {
        return Err(unsupported());
    }
    let capacity = smt_append("+", &length);
    let actual = smt_append("seq.++", &order);
    let lengths = order
        .iter()
        .map(|segment| format!("(seq.len {segment})"))
        .collect::<Vec<_>>();
    let fits = (1..=lengths.len())
        .map(|count| format!("(<= {} capacity)", smt_append("+", &lengths[..count])))
        .collect::<Vec<_>>()
        .join(" ");
    // The verified decimal providers give one through twenty ASCII digits.
    // Framing and append capacity hold for any sequence of that length.
    Ok(format!(
        "(declare-const errno Int)
         (assert (<= (- 9223372036854775808) errno 9223372036854775807))
         (declare-const digits (Seq Int))
         (assert (<= 1 (seq.len digits) 20))
         (define-fun prefix () (Seq Int) {})
         (define-fun suffix () (Seq Int) {})
         (define-fun sign () (Seq Int) {sign})
         (define-fun expected-sign () (Seq Int) (ite (< errno 0) (seq.unit 45) (as seq.empty (Seq Int))))
         (define-fun expected () (Seq Int) (seq.++ {} expected-sign digits {}))
         (define-fun actual () (Seq Int) {actual})
         (define-fun capacity () Int {capacity})
         (assert (not (and (= actual expected) (= capacity (seq.len expected))
                           (<= 0 capacity 9223372036854775807) {fits})))",
        sequence(&prefix), sequence(&suffix), sequence(PREFIX), sequence(SUFFIX),
    ))
}


fn one(signature: &Value, kind: &str) -> Result<String> {
    let Some([arg]) = signature["parameters"].as_array().map(Vec::as_slice) else {
        return Err(unsupported());
    };
    if arg["type"] != kind {
        return Err(unsupported());
    }
    arg["name"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(unsupported)
}

fn providers(package: &Package, catalog: &Catalog, names: &[String; 4]) -> Result<Value> {
    let (magnitude, signature, magnitude_rule) = proof_provider(package, catalog, &names[0])?;
    let argument = one(&signature, "I64")?;
    if signature["result"] != "U64" || magnitude_rule["predicate"]
        != format!("({argument} < 0 and result == -{argument}) or ({argument} >= 0 and result == {argument})")
    { return Err(unsupported()); }
    let (digits, signature, digit_rule) = proof_provider(package, catalog, &names[1])?;
    let argument = one(&signature, "U64")?;
    let record = signature["result"]["struct_impl_hash"]
        .as_str()
        .ok_or_else(unsupported)?;
    if digit_rule["predicate"] != decimal_write::digit_contract(package, record, &argument)? {
        return Err(unsupported());
    }
    let (trim, signature, trim_rule) = proof_provider(package, catalog, &names[2])?;
    let Some([dst, input]) = signature["parameters"].as_array().map(Vec::as_slice) else {
        return Err(unsupported());
    };
    let dst_name = dst["name"].as_str().ok_or_else(unsupported)?;
    let input_name = input["name"].as_str().ok_or_else(unsupported)?;
    if dst["type"] != "&mut [U8]"
        || input["type"]["struct_impl_hash"] != record
        || signature["result"] != "Usize"
        || trim_rule["predicate"]
            != format!("writes_trimmed_record_suffix({dst_name}, {input_name}, 48)")
    {
        return Err(unsupported());
    }
    let (append, _, append_rule) = proof_provider(package, catalog, &names[3])?;
    Ok(json!({
        "magnitude": magnitude,
        "digits": {"implementation_hash": digits, "rule_hash": digit_rule["rule_hash"]},
        "trim": {"implementation_hash": trim, "rule_hash": trim_rule["rule_hash"]},
        "append": {"implementation_hash": append, "rule_hash": append_rule["rule_hash"]},
    }))
}

pub(super) fn prepare(
    package: &Package,
    row: &Value,
    signature: &Value,
    rule: &Value,
    catalog: &Catalog,
    names: &[String; 4],
) -> Result<(String, Value)> {
    let input = one(signature, "AbiResult")?;
    if row["arch"] != "x86_64"
        || row["os"] != "linux"
        || signature["result"] != "ByteVec"
        || rule["kind"] != "ensures"
        || !rule["check_boundary"].is_null()
        || rule["predicate"] != format!("{PREDICATE}{input})")
    {
        return Err(unsupported());
    }
    Ok((input, providers(package, catalog, names)?))
}

pub(super) fn dependencies_verified(
    report: &Value,
    sequence_checks: &[Value],
    providers: &Value,
) -> bool {
    let scalar = report["checks"].as_array().is_some_and(|rows| {
        rows.iter().any(|row| {
            row["body"] == "verified"
                && row["function"].as_str().is_some_and(|name| {
                    report["identities"][name]["implementation_hash"] == providers["magnitude"]
                })
        })
    });
    let proven = |rows: &[Value], role: &str| {
        rows.iter().any(|row| {
            row["status"] == "VERIFIED"
                && row["kind"] == "body_conformance"
                && row["implementation_hash"] == providers[role]["implementation_hash"]
                && row["rule_hash"] == providers[role]["rule_hash"]
        })
    };
    scalar
        && report["record_result_checks"]
            .as_array()
            .is_some_and(|rows| proven(rows, "digits"))
        && proven(sequence_checks, "trim")
        && proven(sequence_checks, "append")
}

#[test]
fn diagnostic_uses_selected_names_and_one_copy_provider() {
    let source = r#"{
        let prefix = &b"Error: Kernel(Errno("[..];
        let suffix = &b"))\n"[..];
        let sign = if errno < 0 { &b"-"[..] } else { &b""[..] };
        let magnitude = math::integer::magnitude(errno as I64);
        let mut buffer = [0u8; 20];
        let start = fmt::trim(&mut buffer, fmt::digits(magnitude));
        let digits = &buffer[start..];
        let length = slice::len(prefix) + slice::len(sign) + slice::len(digits) + slice::len(suffix);
        let mut output: Allocation<U8> = allocation::values(length);
        if !bytes::copy(&mut output, prefix) { builtin::trap(); }
        if !bytes::copy(&mut output, sign) { builtin::trap(); }
        if !bytes::copy(&mut output, digits) { builtin::trap(); }
        if !bytes::copy(&mut output, suffix) { builtin::trap(); }
        allocation::into_values(output)
    }"#;
    assert_eq!(provider_names(source).unwrap(), [
        "math::integer::magnitude", "fmt::digits", "fmt::trim", "bytes::copy",
    ]);
    assert!(conditions(source, "errno").is_ok());
    assert!(conditions(&source.replace("builtin::trap", "runtime::abort"), "errno").is_ok());
    assert!(conditions(&source.replacen("builtin::trap", "runtime::abort", 1), "errno").is_err());
    let mixed = source.replacen("bytes::copy", "other::copy", 1);
    assert!(conditions(&mixed, "errno").is_err());
    assert!(provider_names(&source.replace("fmt::trim", "trim")).is_none());
}
