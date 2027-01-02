//! Render a borrowed prefix only after Frame has checked all slot types,
//! loop forms, direct helper signatures and exits. No owner crosses a loop.
use super::*;

fn expr(e: &E) -> Result<String> {
    Ok(match e {
        E::Binding { id } => format!("v{id}"),
        E::I64 { value } => format!("({value}i64)"),
        E::ArrayLiteral { elements, .. } => {
            let values = elements.iter().map(expr).collect::<Result<Vec<_>>>()?.join(", ");
            format!("[{values}]")
        }
        E::Bool { value } => value.to_string(),
        E::ByteString { bytes, .. } => {
            let literal = bytes.iter().map(|b| format!("\\x{b:02x}")).collect::<String>();
            format!("&b\"{literal}\"[..]")
        }
        E::Integer { ty, value } => match ty {
            ScalarType::I32 => format!("({value}i32)"),
            ScalarType::Usize => format!("{value}usize"),
            ScalarType::U64 => format!("{value}u64"),
            ScalarType::U8 => format!("{value}u8"),
            _ => return Err(invalid("unsupported control integer")),
        },
        E::IntegerConversion { source: ScalarType::Usize, target: ScalarType::I32,
            mode: ast::ConversionMode::Proof, operand } => format!("i32::try_from({}).map_err(|_| ())?", expr(operand)?),
        E::IntegerConversion { source: ScalarType::I32, target: ScalarType::U8,
            mode: ast::ConversionMode::Proof, operand } => format!("u8::try_from({}).map_err(|_| ())?", expr(operand)?),
        E::IntegerConversion { source: ScalarType::I32, target: ScalarType::Usize,
            mode: ast::ConversionMode::Proof, operand } => format!("usize::try_from({}).map_err(|_| ())?", expr(operand)?),
        E::IntegerConversion { source: ScalarType::U8, target: ScalarType::I32,
            mode: ast::ConversionMode::Proof, operand } => format!("i32::from({})", expr(operand)?),
        E::IntegerConversion { source: ScalarType::U8, target: ScalarType::Usize,
            mode: ast::ConversionMode::Proof, operand } => format!("usize::from({})", expr(operand)?),
        E::WordCast { source: ast::WordType::U8, target: ast::WordType::U64, operand } =>
            format!("u64::from({})", expr(operand)?),
        E::WordCast { source: ast::WordType::U64, target: ast::WordType::U8, operand } =>
            format!("({} as u8)", expr(operand)?),
        E::WordCast { source: ast::WordType::U64, target: ast::WordType::I64, operand } =>
            format!("({} as i64)", expr(operand)?),
        E::WordCast { source: ast::WordType::I64, target: ast::WordType::U64, operand } =>
            format!("({} as u64)", expr(operand)?),
        E::WordCast { source: ast::WordType::U64, target: ast::WordType::U32, operand } =>
            format!("({} as u32)", expr(operand)?),
        E::WordCast { source: ast::WordType::U32, target: ast::WordType::U8, operand } =>
            format!("({} as u8)", expr(operand)?),
        E::BitwiseOr { left, right } => format!("({} | {})", expr(left)?, expr(right)?),
        E::WordShift { left_shift, operand, count } if *count < 64 => {
            let op = if *left_shift { "<<" } else { ">>" };
            format!("({} {op} {count})", expr(operand)?)
        }
        E::SliceLen { operand } => format!("({}).len()", expr(operand)?),
        E::LogicalNot { operand } => format!("!({})", expr(operand)?),
        E::LogicalOr { left, right } | E::LogicalAnd { left, right } => {
            let op = if matches!(e, E::LogicalOr { .. }) { "||" } else { "&&" };
            format!("({} {op} {})", expr(left)?, expr(right)?)
        }
        E::Compare { operator, left, right } => {
            let op = match operator {
                Comparison::Equal => "==", Comparison::NotEqual => "!=",
                Comparison::Less => "<", Comparison::LessOrEqual => "<=",
                Comparison::Greater => ">", Comparison::GreaterOrEqual => ">=",
            };
            format!("({} {op} {})", expr(left)?, expr(right)?)
        }
        E::CheckedArithmetic { operator, left, right } => {
            let op = match operator {
                CheckedArithmetic::Divide => "checked_div",
                CheckedArithmetic::Multiply => "checked_mul",
                CheckedArithmetic::Add => "checked_add",
                CheckedArithmetic::Subtract => "checked_sub",
                _ => return Err(invalid("unsupported checked control arithmetic")),
            };
            format!("({}).{op}({}).ok_or(())?", expr(left)?, expr(right)?)
        }
        E::Index { base, index } => format!("*({}).get({}).ok_or(())?", expr(base)?, expr(index)?),
        E::RangeSlice { base, start, end } => {
            let hi = end.as_deref().map(expr).transpose()?.unwrap_or_default();
            format!("({}).get({}..{hi}).ok_or(())?", expr(base)?, expr(start)?)
        }
        E::DirectCall { reference, signature: DirectCallSignature::Borrowed { result, .. }, arguments }
            if *result == BodyType::Scalar(ScalarType::Bool) => {
                let [input, E::Binding { id }] = arguments.as_slice() else { return Err(invalid("invalid writer")); };
                format!("helper_{}({}, &mut v{id})?", reference.impl_hash, expr(input)?)
            }
        E::DirectCall { reference, signature: DirectCallSignature::Borrowed { parameters, .. }, arguments }
            if matches!(parameters.last(), Some(BodyType::Sequence { role: BorrowRole::Exclusive, .. })) => {
                let [input, start, E::Binding { id }] = arguments.as_slice() else {
                    return Err(invalid("invalid cursor writer"));
                };
                format!("helper_{}({}, {}, &mut v{id})?", reference.impl_hash, expr(input)?, expr(start)?)
            }
        E::DirectCall { reference, arguments, .. } => {
            let args = arguments.iter().map(expr).collect::<Result<Vec<_>>>()?.join(", ");
            format!("helper_{}({args})?", reference.impl_hash)
        }
        _ => return Err(invalid("unsupported Rust control expression")),
    })
}

fn block(code: &mut String, statements: &[S], vector: bool) -> Result<()> {
    for stmt in statements {
        match stmt {
            S::Let { id, ty: BodyType::Array { element, .. }, initializer: E::ArrayLiteral { elements, .. } } => {
                let mutable = if matches!(**element, BodyType::Scalar(ScalarType::Usize | ScalarType::U8 | ScalarType::Bool)) { "mut " } else { "" };
                let values = elements.iter().map(expr).collect::<Result<Vec<_>>>()?.join(", ");
                writeln!(code, "let {mutable}v{id} = [{values}];").unwrap();
            }
            S::Let { id, ty, initializer: E::PackageCall { arguments, .. } } if vector && *ty == owner_type() => {
                let [input] = arguments.as_slice() else { return Err(invalid("expected one copy input")); };
                writeln!(code, "let mut v{id} = llmlang_bootstrap_vec_copy({})?;", expr(input)?).unwrap();
            }
            S::Discard { value: E::PackageCall { arguments, .. } } if vector => {
                let [E::Binding { id }, input] = arguments.as_slice() else { return Err(invalid("expected loop append")); };
                writeln!(code, "llmlang_bootstrap_vec_append(&mut v{id}, {})?;", expr(input)?).unwrap();
            }
            S::Let { id, initializer, .. } => {
                writeln!(code, "let mut v{id} = {};", expr(initializer)?).unwrap();
            }
            S::Assign { place: Place::Element { base, index }, value } => {
                let E::Binding { id } = **base else { return Err(invalid("expected offset table")); };
                writeln!(code, "{{ let slot = {}; *v{id}.get_mut(slot).ok_or(())? = {}; }}",
                         expr(index)?, expr(value)?).unwrap();
            }
            S::TempLet { id, initializer: value, .. }
            | S::Assign { place: Place::Local { id }, value } => {
                writeln!(code, "v{id} = {};", expr(value)?).unwrap();
            }
            S::If { condition, then_branch, else_branch } => {
                writeln!(code, "if {} {{", expr(condition)?).unwrap();
                block(code, then_branch, vector)?;
                code.push_str("} else {\n");
                block(code, else_branch, vector)?;
                code.push_str("}\n");
            }
            S::Block { statements } => {
                code.push_str("{\n");
                block(code, statements, vector)?;
                code.push_str("}\n");
            }
            S::Break => code.push_str("break;\n"),
            S::Continue => code.push_str("continue;\n"),
            S::While { condition, body, .. } => {
                writeln!(code, "while {} {{", expr(condition)?).unwrap();
                block(code, body, vector)?;
                code.push_str("}\n");
            }
            S::For { iterator, pattern: Pattern::Binding { id }, body } => {
                writeln!(code, "for &v{id} in {} {{", expr(iterator)?).unwrap();
                block(code, body, vector)?;
                code.push_str("}\n");
            }
            S::Match { scrutinee, arms, .. } if matches!(arms.first().map(|a| &a.pattern), Some(Pattern::ByteString { .. })) => {
                let view = expr(scrutinee)?;
                for (i, arm) in arms.iter().enumerate() {
                    if i != 0 { code.push_str("else "); }
                    match &arm.pattern {
                        Pattern::ByteString { bytes, .. } =>
                            writeln!(code, "if {view} == &{bytes:?}[..] {{").unwrap(),
                        Pattern::Wildcard => code.push_str("{\n"),
                        _ => return Err(invalid("unexpected literal arm")),
                    }
                    block(code, &arm.statements, vector)?;
                    code.push_str("}\n");
                }
            }
            S::Match { scrutinee: E::DirectCall { reference, arguments,
                signature: DirectCallSignature::Checked { .. } }, arms, temporary: None } => {
                let (dst, reject) = checked_join(arms)?;
                let [arg] = arguments.as_slice() else { return Err(invalid("checked call arity")); };
                writeln!(code, "v{dst} = match helper_{}({}) {{ Ok(value) => value, Err(_) => {{",
                         reference.impl_hash, expr(arg)?).unwrap();
                block(code, reject, vector)?;
                code.push_str("} };\n");
            }
            S::Match { scrutinee, arms, .. } => {
                let [hit, miss] = arms.as_slice() else { return Err(invalid("unsupported control match")); };
                let Pattern::ByteRanges { ranges } = &hit.pattern else { return Err(invalid("expected byte ranges")); };
                let patterns = ranges.iter().map(|r| format!("{}..={}", r.start, r.end))
                    .collect::<Vec<_>>().join(" | ");
                writeln!(code, "if matches!({}, {patterns}) {{", expr(scrutinee)?).unwrap();
                block(code, &hit.statements, vector)?;
                code.push_str("} else {\n");
                block(code, &miss.statements, vector)?;
                code.push_str("}\n");
            }
            S::Return { value } if !vector => writeln!(code, "return Ok({});", expr(value)?).unwrap(),
            S::Return { value: E::Binding { id } } if vector => {
                writeln!(code, "return Ok(v{id});").unwrap();
            }
            S::Return { value: E::DirectCall { reference, arguments, .. } } if vector => {
                let args = arguments.iter().map(expr).collect::<Result<Vec<_>>>()?.join(", ");
                writeln!(code, "return helper_{}({args});", reference.impl_hash).unwrap();
            }
            S::Return { value: E::PackageCall { arguments, .. } } if vector => {
                let [input] = arguments.as_slice() else { return Err(invalid("expected one vector input")); };
                writeln!(code, "return llmlang_bootstrap_vec_copy({});", expr(input)?).unwrap();
            }
            _ => return Err(invalid("unsupported Rust control statement")),
        }
    }
    Ok(())
}

pub(super) fn function(code: &mut String, name: &str, params: &[BodyType], frame: &Frame,
                       statements: &[S], suffix: Option<&[Step<'_>]>) -> Result<()> {
    let mut arguments = Vec::new();
    for (i, ty) in params.iter().enumerate() {
        let ty = match Kind::of(ty)? {
            Kind::I32 => "i32",
            Kind::Size => "usize",
            Kind::Byte => "u8",
            Kind::Bool => "bool",
            Kind::View => "&[u8]",
            Kind::Exclusive => "&mut [u8]",
            _ => return Err(invalid("unsupported Rust control parameter")),
        };
        arguments.push(format!("v{i}: {ty}"));
    }
    let result = if suffix.is_some() { "Vec<u8>" } else if frame.bool_result { "bool" } else if frame.signed_result { "i32" } else { "usize" };
    writeln!(code, "#[allow(unused_parens, unused_mut)]\n{name}({}) -> Result<{result}, ()> {{",
             arguments.join(", ")).unwrap();
    for id in &frame.temps {
        writeln!(code, "let mut v{id};").unwrap();
    }
    block(code, statements, suffix.is_some())?;
    if let Some(steps) = suffix {
        rust::emit(code, steps);
    }
    code.push_str("}\n");
    Ok(())
}
