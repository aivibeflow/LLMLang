//! Render the shared linear schedule using the existing callable vector
//! runtime. The runtime aborts on failed reservation. Only ordinary exits
//! run the scheduled drops, after evaluating and moving the result.
use super::{Comparison, E, Init, Step};
use std::fmt::Write;

fn expr(value: &E) -> String {
    match value {
        E::ByteString { bytes, .. } => format!("&{bytes:?}[..]"),
        E::Binding { id } => format!("v{id}"),
        E::Integer { ty: super::ScalarType::U8, value } => format!("{value}u8"),
        E::Integer { value, .. } => format!("{value}usize"),
        E::ArrayLiteral { elements, .. } => {
            let values = elements.iter().map(expr).collect::<Vec<_>>().join(", ");
            format!("&[{values}][..]")
        }
        E::Index { base, index } => format!("{}[{}]", expr(base), expr(index)),
        E::SliceLen { operand } => format!("({}).len()", expr(operand)),
        E::RangeSlice { base, start, end } => {
            let hi = end.as_deref().map(expr).unwrap_or_default();
            format!("&({})[{}..{hi}]", expr(base), expr(start))
        }
        E::LogicalOr { left, right } => format!("{} || {}", expr(left), expr(right)),
        E::Compare { operator, left, right } => {
            let op = match operator {
                Comparison::NotEqual => "!=",
                Comparison::LessOrEqual => "<=",
                Comparison::Equal => "==",
                _ => unreachable!("unplanned comparison"),
            };
            format!("{} {op} {}", expr(left), expr(right))
        }
        _ => unreachable!("unplanned vector expression"),
    }
}

fn init(value: &Init<'_>) -> String {
    match value {
        Init::Copy(input) => format!("llmlang_bootstrap_vec_copy({})?", expr(input)),
        Init::Take(id) => format!("v{id}"),
    }
}

pub(super) fn emit(code: &mut String, steps: &[Step<'_>]) {
    for step in steps {
        match step {
            Step::View(id, value) => writeln!(code, "let v{id}: &[u8] = {};", expr(value)).unwrap(),
            Step::Size(id, value) => writeln!(code, "let v{id}: usize = {};", expr(value)).unwrap(),
            Step::Owner(id, value) => writeln!(code, "let mut v{id} = {};", init(value)).unwrap(),
            Step::Append(id, input) => {
                writeln!(code, "llmlang_bootstrap_vec_append(&mut v{id}, {})?;", expr(input)).unwrap();
            }
            Step::Guard(condition, arm) => {
                writeln!(code, "if {} {{", expr(condition)).unwrap();
                emit(code, arm);
                code.push_str("}\n");
            }
            Step::Exit(result, drops) => {
                writeln!(code, "let result = {};", init(result)).unwrap();
                for id in drops {
                    writeln!(code, "drop(v{id});").unwrap();
                }
                code.push_str("return Ok(result);\n");
            }
        }
    }
}

pub(super) fn render(count: u32, steps: &[Step<'_>]) -> String {
    let params = (0..count).map(|i| format!("v{i}: &[u8]")).collect::<Vec<_>>().join(", ");
    let mut code = include_str!("../../server/bootstrap_vector_runtime.rs").to_owned();
    writeln!(code, "\npub fn run({params}) -> Result<Vec<u8>, ()> {{").unwrap();
    emit(&mut code, steps);
    code.push_str("}\n");
    code
}
