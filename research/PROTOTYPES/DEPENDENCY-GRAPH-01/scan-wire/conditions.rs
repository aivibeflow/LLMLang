//! Ordinary sequence transport from checked v3 terms. No AST recognition,
//! query selection, solver invocation, or evidence admission.
use llmlang_spg::canonical_ast::verification_ir::terms::{Obligation, Sort, Term};

type Result<T> = std::result::Result<T, &'static str>;

fn scalar(sort: Sort) -> &'static str {
    match sort {
        Sort::Bool => "Bool",
        Sort::Int => "Int",
        Sort::BV8 => "(_ BitVec 8)",
        Sort::Bools => "(Array Int Bool)",
        Sort::Ints => "(Array Int Int)",
        Sort::Bytes => "(Array Int (_ BitVec 8))",
    }
}

// Obligation validates arity, sorts, atom types and lexical binding.
// Keep layout separate from term semantics for legacy wire-key stability.
#[derive(Clone, Copy, PartialEq)]
enum Layout {
    Violation,
    Path,
    Inline,
}

fn render(t: &Term, layout: Layout) -> Result<String> {
    use Layout::*;
    let op = match t.op.as_str() {
        "symbol" => return Ok(t.atom.as_str().ok_or("invalid symbol")?.into()),
        "bool" => return Ok(t.atom.to_string()),
        "int" => return match t.atom.as_u64() {
            Some(u64::MAX) => Ok("max_usize".into()),
            Some(n) => Ok(n.to_string()),
            None => Err("unsupported integer literal"),
        },
        "bound" => return Ok("j".into()),
        "prefix" => {
            let [limit, body] = t.args.as_slice() else { return Err("invalid prefix") };
            return Ok(format!(
                "(forall ((j Int)) (=> (and (<= 0 j) (< j {}))\n                 {}))",
                render(limit, Inline)?, render(body, Inline)?
            ));
        }
        "eq" => "=",
        "lt" => "<",
        "le" => "<=",
        "gt" => ">",
        "add" => "+",
        "implies" => "=>",
        op @ ("and" | "or" | "not" | "select" | "store") => op,
        _ => return Err("outside traversal transport"),
    };
    let paths = layout == Violation && op == "or";
    let mut out = format!("({op}");
    for (i, child) in t.args.iter().enumerate() {
        // The legacy emitter joins paths by LF, leaves a blank guard
        // field on unguarded paths and wraps long postconditions.
        out.push_str(match (layout, op, i, t.args.len()) {
            (Violation, "or", 1.., _) => "\n",
            (Path, "and", 1, 2) => "  ",
            (Inline, "and", 3, 6..) => "\n                 ",
            _ => " ",
        });
        out.push_str(&render(child, if paths { Path } else { Inline })?);
    }
    out.push(')');
    Ok(out)
}

/// Serialize the original ordered declarations, premise and violation.
/// The vocabulary is closed to avoid SMT reserved words and binder capture.
/// No term is inferred from a declaration, phase, function or source name.
pub fn conditions(q: &Obligation) -> Result<String> {
    let [domain] = q.premises() else { return Err("expected one domain premise") };
    let mut wire = format!("(define-fun max_usize () Int {})", u64::MAX);
    for (name, sort) in q.declarations() {
        match (name.as_str(), sort) {
            ("len" | "cursor" | "calls", Sort::Int)
            | ("bytes", Sort::Bytes)
            | ("needle", Sort::BV8)
            | ("indices", Sort::Ints)
            | ("yielded", Sort::Bools) => {}
            _ => return Err("unsupported traversal declaration"),
        }
        wire.push_str(if *sort == Sort::BV8 { " " } else { "\n        " });
        wire.push_str(&format!("(declare-const {name} {})", scalar(*sort)));
    }
    wire.push_str(&format!("\n        (assert {})", render(domain, Layout::Inline)?));
    wire.push_str(&format!("\n        (assert {})", render(q.violation(), Layout::Violation)?));
    Ok(wire)
}
