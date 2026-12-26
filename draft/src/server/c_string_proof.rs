//! Compose the byte scan and append contracts at the owned C-string boundary.

use super::native::{self, Catalog};
use super::sequence_proof::{direct_callee, path_is, proof_provider, unsupported};
use super::{Package, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, BinOp, Block, Expr, ExprCall, Lit, Stmt, UnOp};

pub(super) const PREDICATE: &str = "owns_c_string(";

fn initializer(statement: &mut Stmt) -> Result<&mut Expr> {
    let Stmt::Local(local) = statement else {
        return Err(unsupported());
    };
    Ok(&mut local.init.as_mut().ok_or_else(unsupported)?.expr)
}

fn call(expression: &mut Expr) -> Result<&mut ExprCall> {
    let Expr::Call(call) = expression else {
        return Err(unsupported());
    };
    Ok(call)
}

fn guarded_call(statement: &mut Stmt) -> Result<&mut ExprCall> {
    let Stmt::Expr(Expr::If(branch), None) = statement else {
        return Err(unsupported());
    };
    let Expr::Unary(test) = branch.cond.as_mut() else {
        return Err(unsupported());
    };
    if !matches!(test.op, UnOp::Not(_)) {
        return Err(unsupported());
    }
    call(&mut test.expr)
}

fn byte(expression: &Expr, suffix: &str) -> Result<u8> {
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
    value.base10_parse().map_err(|_| unsupported())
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
        if source.len() > 4096 || matches!(input, "buffer" | "nul_position" | "position") {
            return Err(unsupported());
        }
        let input: syn::Ident = syn::parse_str(input).map_err(|_| unsupported())?;
        let mut body: Block = syn::parse_str(source).map_err(|_| unsupported())?;
        let [allocate, lookup, copy, Stmt::Expr(Expr::Match(result), None)] =
            body.stmts.as_mut_slice()
        else {
            return Err(unsupported());
        };
        let allocate = call(initializer(allocate)?)?;
        if allocate.args.len() != 1 {
            return Err(unsupported());
        }
        let Expr::Binary(capacity) = &mut allocate.args[0] else {
            return Err(unsupported());
        };
        let capacity_extra = byte(&capacity.right, "usize")?;
        capacity.right = Box::new(parse_quote!(__capacity_extra));

        let find = call(initializer(lookup)?)?;
        let find_name = direct_callee(find, 2)?;
        let find_function = find.func.clone();
        let needle = byte(&find.args[1], "u8")?;
        find.args[1] = parse_quote!(__needle);

        let copy = guarded_call(copy)?;
        let append_name = direct_callee(copy, 2)?;
        let append_function = copy.func.clone();

        let [error, success] = result.arms.as_mut_slice() else {
            return Err(unsupported());
        };
        let error = call(&mut error.body)?;
        if error.args.len() != 2 {
            return Err(unsupported());
        }
        let index_offset = if path_is(&error.args[1], "position") {
            0
        } else if let Expr::Binary(offset) = &error.args[1] {
            if !offset.attrs.is_empty()
                || !matches!(offset.op, BinOp::Add(_))
                || !path_is(&offset.left, "position")
            {
                return Err(unsupported());
            }
            byte(&offset.right, "usize")?
        } else {
            return Err(unsupported());
        };
        error.args[1] = parse_quote!(__index);

        let Expr::Block(success) = success.body.as_mut() else {
            return Err(unsupported());
        };
        let [append, _] = success.block.stmts.as_mut_slice() else {
            return Err(unsupported());
        };
        let append = guarded_call(append)?;
        if append.args.len() != 2 {
            return Err(unsupported());
        }
        let Expr::Reference(terminator) = &mut append.args[1] else {
            return Err(unsupported());
        };
        let Expr::Array(terminator) = terminator.expr.as_mut() else {
            return Err(unsupported());
        };
        if terminator.elems.len() != 1 {
            return Err(unsupported());
        }
        let terminal_byte = byte(&terminator.elems[0], "u8")?;
        terminator.elems[0] = parse_quote!(__terminator);

        let expected: Block = parse_quote!({
            let mut buffer: Allocation<U8> = allocation::values(slice::len(#input) + __capacity_extra);
            let nul_position = #find_function(#input, __needle);
            if !#append_function(&mut buffer, #input) { builtin::trap(); }
            match nul_position {
                Some(position) => c_string::nul_error(buffer, __index),
                None => {
                    if !#append_function(&mut buffer, &[__terminator]) { builtin::trap(); }
                    c_string::from_terminated(buffer)
                }
            }
        });
        if body.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(unsupported());
        }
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

pub(super) fn query(
    package: &Package,
    signature: &Value,
    rule: &Value,
    source: &str,
    catalog: &Catalog,
) -> Result<(String, Value)> {
    let (conversion, _, providers) = prepare(package, signature, rule, source, catalog)?;
    Ok((conversion.conditions(), providers))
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
        "slice::len",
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

/// Derive the same proof inputs from the canonical comparison and exact archived call selections.
#[cfg(test)]
pub(super) fn comparison_query(
    package: &Package,
    ast: &Value,
    catalog: &Catalog,
) -> Result<(String, Value)> {
    use llmlang_spg::{canonical_ast::PackageCall, semantic_identity::interface_hash};
    if ast["body"]["kind"] != "owned_c_string" {
        return Err(unsupported());
    }
    llmlang_spg::canonical_ast::encode_body(ast).map_err(super::validation)?;
    let node = &ast["body"];
    let scan: PackageCall = serde_json::from_value(node["scan"]["call"].clone())?;
    let append: PackageCall = serde_json::from_value(node["copy"]["call"].clone())?;
    let trap: PackageCall = serde_json::from_value(node["on_append_failure"].clone())?;
    for call in [&scan, &append, &trap] {
        let binding = catalog
            .get(&call.qualified_interface)
            .ok_or_else(unsupported)?;
        let (_, implementation) =
            binding.select(native::LINUX_X86_64, &package.tables["functions"])?;
        let row = &package.tables["functions"][implementation];
        let signature = row["function_signature_hash"]
            .as_str()
            .ok_or_else(unsupported)?;
        if signature != call.function_signature_hash
            || binding.pin.required_contract_hash != call.required_contract_hash
            || call.required_interface_hash
                != interface_hash(
                    &call.qualified_interface,
                    &call.required_contract_hash,
                    signature,
                )
                .map_err(super::validation)?
        {
            return Err(super::validation(
                "C-string comparison selects a different provider prototype or contract",
            ));
        }
    }
    let byte = |value: &Value| -> Result<u8> {
        value
            .as_u64()
            .and_then(|value| u8::try_from(value).ok())
            .ok_or_else(unsupported)
    };
    let source = Source {
        find: scan.qualified_interface.replace('.', "::"),
        append: append.qualified_interface.replace('.', "::"),
        conversion: Conversion {
            capacity_extra: byte(&node["capacity"]["extra_bytes"])?,
            needle: byte(&node["scan"]["needle"])?,
            terminator: byte(&node["outcomes"][1]["append"][0])?,
            index_offset: 0,
        },
    };
    Ok((
        source.conversion.conditions(),
        source.providers(package, catalog)?,
    ))
}

// Exercise the existing query adapter independently from the bounded executable comparison.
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
