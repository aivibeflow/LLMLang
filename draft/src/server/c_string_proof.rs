//! Compose the byte scan and append contracts at the owned C-string boundary.

use super::native::{self, Catalog};
use super::sequence_proof::{direct_callee, proof_provider, unsupported};
use super::{Package, Result};
use serde_json::{json, Value};
use syn::{BinOp, Block, Expr, ExprCall, Lit, Stmt, UnOp};

pub(super) const PREDICATE: &str = "owns_c_string(";

fn initializer(statement: &Stmt) -> Result<&Expr> {
    let Stmt::Local(local) = statement else {
        return Err(unsupported());
    };
    Ok(&local.init.as_ref().ok_or_else(unsupported)?.expr)
}

fn call(expression: &Expr) -> Result<&ExprCall> {
    let Expr::Call(call) = expression else {
        return Err(unsupported());
    };
    Ok(call)
}

fn guarded_call(statement: &Stmt) -> Result<&ExprCall> {
    let Stmt::Expr(Expr::If(branch), None) = statement else {
        return Err(unsupported());
    };
    let Expr::Unary(test) = branch.cond.as_ref() else {
        return Err(unsupported());
    };
    if !matches!(test.op, UnOp::Not(_)) {
        return Err(unsupported());
    }
    call(&test.expr)
}

fn byte<'a>(expression: &'a Expr, suffix: &str) -> Result<(&'a syn::LitInt, u8)> {
    let Expr::Lit(expression) = expression else {
        return Err(unsupported());
    };
    let Lit::Int(value) = &expression.lit else {
        return Err(unsupported());
    };
    if !expression.attrs.is_empty()
        || !matches!(value.suffix(), "" | "u8" | "usize")
        || !value.suffix().is_empty() && value.suffix() != suffix
    {
        return Err(unsupported());
    }
    Ok((value, value.base10_parse().map_err(|_| unsupported())?))
}

struct Source {
    find: String,
    append: String,
    conversion: Conversion,
}

/// The checked inputs to the owned-byte contract, independent of source or solver syntax.
#[derive(serde::Serialize)]
pub(super) struct Conversion {
    capacity_extra: u8,
    needle: u8,
    terminator: u8,
    index_offset: u8,
}

impl Source {
    fn parse(source: &str, input: &str) -> Result<Self> {
        if source.len() > 4096 {
            return Err(unsupported());
        }
        let body: Block = syn::parse_str(source).map_err(|_| unsupported())?;
        let [allocate, lookup, copy, Stmt::Expr(Expr::Match(result), None)] =
            body.stmts.as_slice()
        else {
            return Err(unsupported());
        };
        let allocate = call(initializer(allocate)?)?;
        if allocate.args.len() != 1 {
            return Err(unsupported());
        }
        let Expr::Binary(capacity) = &allocate.args[0] else {
            return Err(unsupported());
        };
        let (extra_literal, capacity_extra) = byte(&capacity.right, "usize")?;

        let find = call(initializer(lookup)?)?;
        let find_name = direct_callee(find, 2)?;
        let (needle_literal, needle) = byte(&find.args[1], "u8")?;

        let copy = guarded_call(copy)?;
        let append_name = direct_callee(copy, 2)?;

        let [error, success] = result.arms.as_slice() else {
            return Err(unsupported());
        };
        let error = call(&error.body)?;
        if error.args.len() != 2 {
            return Err(unsupported());
        }
        let (offset_literal, index_offset) = match &error.args[1] {
            Expr::Path(_) => (None, 0),
            Expr::Binary(offset) if offset.attrs.is_empty() && matches!(offset.op, BinOp::Add(_)) => {
                let (literal, value) = byte(&offset.right, "usize")?;
                (Some(literal), value)
            }
            _ => return Err(unsupported()),
        };

        let Expr::Block(success) = success.body.as_ref() else {
            return Err(unsupported());
        };
        let [append, _] = success.block.stmts.as_slice() else {
            return Err(unsupported());
        };
        let append = guarded_call(append)?;
        if append.args.len() != 2 {
            return Err(unsupported());
        }
        let Expr::Reference(terminator) = &append.args[1] else {
            return Err(unsupported());
        };
        let Expr::Array(terminator) = terminator.expr.as_ref() else {
            return Err(unsupported());
        };
        if terminator.elems.len() != 1 {
            return Err(unsupported());
        }
        let (terminal_literal, terminal_byte) = byte(&terminator.elems[0], "u8")?;
        llmlang_spg::canonical_ast::c_string::check_flow(
            &body, input, extra_literal, needle_literal, terminal_literal, offset_literal,
        ).map_err(|_| unsupported())?;
        Ok(Self {
            find: find_name,
            append: append_name,
            conversion: Conversion {
                capacity_extra,
                needle,
                terminator: terminal_byte,
                index_offset,
            },
        })
    }
}

impl Conversion {
    /// Render the existing solver query for the checked conversion values.
    pub(super) fn conditions(&self) -> String {
        let Self {
            capacity_extra,
            needle,
            terminator,
            index_offset,
            ..
        } = self;
        // The native Rust byte slice has at most isize::MAX bytes. After successful allocation,
        // append starts on an empty owner. The two conversion boundaries accept
        // exactly the represented input/index or the singly terminated bytes.
        format!(
            "(declare-const input (Seq Int))
             (define-fun len () Int (seq.len input))
             (define-fun capacity () Int (+ len {capacity_extra}))
             (define-fun copied () (Seq Int) input)
             (define-fun expected_index () Int (seq.indexof input (seq.unit 0) 0))
             (define-fun scan_index () Int (seq.indexof input (seq.unit {needle}) 0))
             (define-fun error_index () Int (+ scan_index {index_offset}))
             (define-fun terminated () (Seq Int) (seq.++ copied (seq.unit {terminator})))
             (define-fun terminated_index () Int
               (ite (>= expected_index 0) expected_index (ite (= {terminator} 0) len (- 1))))
             (assert (<= 0 len 9223372036854775807))
             (assert (or
               (not (= capacity (+ len 1)))
               (> len capacity)
               (not (= copied input))
               (and (>= scan_index 0)
                    (or (< expected_index 0) (not (= error_index expected_index))))
               (and (< scan_index 0)
                    (or (>= expected_index 0) (> (+ len 1) capacity)
                        (not (= terminated (seq.++ input (seq.unit 0))))
                        (not (= terminated_index len))))))"
        )
    }
}

impl Source {
    fn providers(&self, package: &Package, catalog: &Catalog) -> Result<Value> {
        let (find, signature, find_rule) = proof_provider(package, catalog, &self.find)?;
        let Some([bytes, needle]) = signature["parameters"].as_array().map(Vec::as_slice) else {
            return Err(unsupported());
        };
        let bytes_name = bytes["name"].as_str().ok_or_else(unsupported)?;
        let needle_name = needle["name"].as_str().ok_or_else(unsupported)?;
        if bytes["type"] != "ByteSlice"
            || needle["type"] != "U8"
            || signature["result"]
                != if package.is_unified_profile() {
                    "Option<USize>"
                } else {
                    "Option<Usize>"
                }
            || find_rule["predicate"] != format!("first_byte({bytes_name}, {needle_name})")
        {
            return Err(unsupported());
        }
        let (append, signature, append_rule) = proof_provider(package, catalog, &self.append)?;
        let Some([output, input]) = signature["parameters"].as_array().map(Vec::as_slice) else {
            return Err(unsupported());
        };
        let output_name = output["name"].as_str().ok_or_else(unsupported)?;
        let input_name = input["name"].as_str().ok_or_else(unsupported)?;
        if output["type"] != "&mut Allocation<U8>"
            || input["type"] != "Sequence<U8>"
            || signature["result"] != "Bool"
            || append_rule["predicate"]
                != format!("appends_bytes_within_capacity({output_name}, {input_name})")
        {
            return Err(unsupported());
        }
        Ok(json!([
            {"implementation_hash": find, "rule_hash": find_rule["rule_hash"]},
            {"implementation_hash": append, "rule_hash": append_rule["rule_hash"]},
        ]))
    }
}

pub(super) fn prepare(
    package: &Package,
    signature: &Value,
    rule: &Value,
    source: &str,
    catalog: &Catalog,
) -> Result<(Conversion, [String; 2], Value)> {
    let Some([input]) = signature["parameters"].as_array().map(Vec::as_slice) else {
        return Err(unsupported());
    };
    let name = input["name"].as_str().ok_or_else(unsupported)?;
    let checked_boundaries = [
        native::SLICE_LEN,
        "allocation::values",
        "c_string::from_terminated",
        "c_string::nul_error",
    ];
    if input["type"] != "ByteSlice"
        || signature["result"] != "CStringResult"
        || rule["kind"] != "ensures"
        || !rule["check_boundary"].is_null()
        || rule["predicate"] != format!("{PREDICATE}{name})")
        || !checked_boundaries.into_iter().all(|op| {
            native::collection_operation_is_intrinsic(
                op,
                &package.manifest.language_version,
                catalog,
            )
        })
    {
        return Err(unsupported());
    }
    let source = Source::parse(source, name)?;
    let providers = source.providers(package, catalog)?;
    Ok((source.conversion, [source.find, source.append], providers))
}

#[test]
#[ignore = "requires Z3"]
fn owned_c_string_query_rejects_mutated_conversion_values() {
    use crate::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};

    let original = "{ let mut buffer: Allocation<U8> = allocation::values(slice::len(input) + 1);
        let nul_position = stdlib::first_byte(input, 0u8);
        if !stdlib::append_bytes(&mut buffer, input) { builtin::trap(); }
        match nul_position {
            Some(position) => c_string::nul_error(buffer, position),
            None => {
                if !stdlib::append_bytes(&mut buffer, &[0u8]) { builtin::trap(); }
                c_string::from_terminated(buffer)
            }
        }
    }";
    let renamed = original.replace("input", "buffer").replace("mut buffer:", "mut bytes:")
        .replace("&mut buffer", "&mut bytes").replace("nul_error(buffer", "nul_error(bytes")
        .replace("terminated(buffer", "terminated(bytes").replace("position", "found");
    let checked = Source::parse(&renamed, "buffer").unwrap();
    assert_eq!(checked.conversion.conditions(), Source::parse(original, "input").unwrap().conversion.conditions());
    for changed in [
        renamed.replace("bytes, found", "bytes, buffer"),
        renamed.replace("bytes, found", "bytes, nul_found + 1"),
        renamed.replace("mut bytes, buffer", "mut bytes, bytes"),
        renamed.replace("mut bytes:", "mut buffer:"),
    ] {
        assert_ne!(changed, renamed);
        assert!(Source::parse(&changed, "buffer").is_err());
    }
    let mut solver = Solver::spawn().expect("configured C-string solver");
    let mut verdict = |source: &str, witness: &str| {
        let source = Source::parse(source, "input").expect("recognized C-string operation");
        let query = format!("{}\n{witness}", source.conversion.conditions());
        solver
            .check(&query, &[], false, Instant::now() + Duration::from_secs(5))
            .unwrap()
    };
    assert!(matches!(verdict(original, ""), Outcome::Unsat(_)));
    for (from, to, witness) in [
        ("+ 1", "+ 0", "(assert (= len 0))"),
        (
            "input, 0u8",
            "input, 1u8",
            "(assert (= input (seq.unit 0)))",
        ),
        ("&[0u8]", "&[1u8]", "(assert (= len 0))"),
        (
            "buffer, position",
            "buffer, position + 1",
            "(assert (= input (seq.unit 0)))",
        ),
    ] {
        let mutated = original.replace(from, to);
        assert_ne!(mutated, original);
        assert!(
            matches!(verdict(&mutated, witness), Outcome::Sat(_)),
            "{from}"
        );
    }
}
