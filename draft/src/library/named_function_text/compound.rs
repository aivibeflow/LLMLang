//! Shared named-syntax printer for the admitted compound body shapes.
//! The shape-specific projections and graph checks still establish semantics.
use crate::{invalid, Result};
use syn::{BinOp, Block, Expr, Lit, Pat, Path, Stmt, Type};

pub(super) fn parse(source: &str) -> Result<Block> {
    syn::parse_str(source).map_err(|error| invalid(error.to_string()))
}

/// Normalize plain groups before extracting operands and binding slots.
/// Stored text still has to match the generated spelling on replay.
pub(super) fn parse_ungrouped(source: &str) -> Result<Block> {
    use syn::visit_mut::VisitMut;
    let mut block = parse(source)?;
    crate::canonical_ast::lexical::Ungroup.visit_block_mut(&mut block);
    // The renderer prints operands verbatim. Let syn restore just the groups
    // required by precedence and associativity before rendering the tree.
    syn::parse2(quote::quote!(#block)).map_err(|error| invalid(error.to_string()))
}

pub(super) fn render(body: &Block) -> Result<String> {
    block(body, 0)
}

pub(super) fn check_canonical(body: &Block, text: &str) -> Result<()> {
    if render(body)? != text {
        return Err(invalid("noncanonical named compound body text"));
    }
    Ok(())
}

/// The submitted block is already canonical. Give the template the
/// same punctuation (notably the final match arm) before comparing slots.
pub(super) fn matches_bindings(
    body: &Block,
    expected: Block,
    signature: &crate::FunctionSignature,
    parameters: &[&str],
) -> Result<bool> {
    let expected = parse(&render(&expected)?)?;
    Ok(crate::canonical_ast::lexical::matched_parameters(
        body, expected, &signature.typed, parameters,
    ).is_some())
}

fn block(body: &Block, depth: usize) -> Result<String> {
    let indent = "    ".repeat(depth);
    let inner = format!("{indent}    ");
    let mut text = String::from("{\n");
    for statement in &body.stmts {
        text.push_str(&inner);
        text.push_str(&render_statement(statement, depth + 1)?);
        text.push('\n');
    }
    text.push_str(&indent);
    text.push('}');
    Ok(text)
}

/// Split a relative qualified path without guessing its package boundary.
/// Only the final identifier can carry a specialization.
pub(super) fn qualified_call(path: &Path) -> Option<(String, &syn::PathArguments)> {
    let segments = &path.segments;
    if path.leading_colon.is_some() || segments.len() < 2
        || segments.iter().take(segments.len() - 1).any(|s| !s.arguments.is_none())
    {
        return None;
    }
    let name = segments.iter().map(|s| s.ident.to_string()).collect::<Vec<_>>().join(".");
    Some((name, &segments.last()?.arguments))
}

/// Read a plain qualified callee in the named and native projections.
/// Specialization syntax is reserved for callers that check type arguments.
pub fn plain_qualified_call(path: &syn::ExprPath) -> Option<String> {
    if !path.attrs.is_empty() || path.qself.is_some() { return None; }
    let (name, arguments) = qualified_call(&path.path)?;
    // ADR-066 reserves a pinned enum path for a variant constructor.
    // Keep it printable by name() without classifying it as a provider.
    if crate::constant::source_constant_pin(&path.path.segments[0].ident.to_string()).is_some() {
        return None;
    }
    arguments.is_none().then_some(name)
}

pub(super) fn name(path: &Path) -> Result<String> {
    if let Some((qualified, arguments)) = qualified_call(path) {
        let bad = || invalid("expected a plain compound body path");
        let name = qualified.replace('.', "::");
        let syn::PathArguments::AngleBracketed(args) = arguments else {
            return if arguments.is_none() { Ok(name) } else { Err(bad()) };
        };
        let Some(syn::GenericArgument::Type(Type::Path(ty))) = args.args.first() else {
            return Err(bad());
        };
        if args.colon2_token.is_none() || args.args.len() != 1 || ty.qself.is_some() {
            return Err(bad());
        }
        let pin = ty.path.get_ident()
            .filter(|id| crate::structure::source_record_pin(&id.to_string()).is_some())
            .ok_or_else(bad)?;
        return Ok(format!("{name}::<{pin}>"));
    }
    if path.leading_colon.is_none() && path.segments.len() == 1 {
        let segment = &path.segments[0];
        if let syn::PathArguments::AngleBracketed(args) = &segment.arguments {
            if !args.args.is_empty() {
                let names = args.args.iter().map(|arg| match arg {
                    syn::GenericArgument::Type(Type::Path(ty)) if ty.qself.is_none() => name(&ty.path),
                    _ => Err(invalid("expected a named type argument")),
                }).collect::<Result<Vec<_>>>()?;
                let separator = if args.colon2_token.is_some() { "::" } else { "" };
                return Ok(format!("{}{separator}<{}>", segment.ident, names.join(", ")));
            }
        }
    }
    if path.leading_colon.is_some() || path.segments.iter().any(|part| !part.arguments.is_none()) {
        return Err(invalid("expected a plain compound body path"));
    }
    Ok(path.segments.iter().map(|part| part.ident.to_string()).collect::<Vec<_>>().join("::"))
}

/// Only a propagation expression can discard its payload here.
/// Ignore grouping without peeling attributes or accepting an arbitrary statement.
pub(super) fn discarded_try(value: &Expr) -> bool {
    matches!(crate::canonical_ast::byte_expression_source::unparenthesized(value), Expr::Try(_))
}

/// Locals and closure signatures retain the same source type names. In
/// particular a pull can return an option over a declared type variable.
fn annotation(ty: &Type, depth: usize) -> Result<String> {
    match ty {
        Type::Path(ty) if ty.qself.is_none() => name(&ty.path),
        Type::Tuple(types) => {
            let items = types.elems.iter().map(|item| match item {
                Type::Path(ty) if ty.qself.is_none() => name(&ty.path),
                _ => Err(invalid("expected a named tuple type")),
            }).collect::<Result<Vec<_>>>()?;
            Ok(tuple(&items))
        }
        Type::Array(array) if matches!(&*array.elem, Type::Path(ty)
            if ty.qself.is_none() && ty.path.is_ident("U8"))
            && matches!(array.len, Expr::Lit(syn::ExprLit { lit: Lit::Int(_), .. })) =>
            Ok(format!("[U8; {}]", expr(&array.len, depth)?)),
        Type::Array(_) => Err(invalid("expected a fixed byte array")),
        _ => Err(invalid("expected a named compound type")),
    }
}

fn render_statement(statement: &Stmt, depth: usize) -> Result<String> {
    match statement {
        Stmt::Local(local) if local.attrs.is_empty() => {
            let (pat, annotation) = match &local.pat {
                Pat::Type(typed) if typed.attrs.is_empty() =>
                    (typed.pat.as_ref(), format!(": {}", annotation(&typed.ty, depth)?)),
                pat => (pat, String::new()),
            };
            let init = local.init.as_ref().ok_or_else(|| invalid("missing compound initializer"))?;
            let binding = pattern(pat)?;
            let diverge = match &init.diverge {
                None => String::new(),
                Some((_, otherwise)) => format!(" else {}", expr(otherwise, depth)?),
            };
            Ok(format!("let {binding}{annotation} = {}{diverge};", expr(&init.expr, depth)?))
        }
        Stmt::Expr(Expr::While(loop_), None) if loop_.attrs.is_empty() && loop_.label.is_none() =>
            Ok(format!("while {} {}", expr(&loop_.cond, depth)?, block(&loop_.body, depth)?)),
        Stmt::Expr(Expr::ForLoop(loop_), None) if loop_.attrs.is_empty() && loop_.label.is_none() =>
            Ok(format!("for {} in {} {}", pattern(&loop_.pat)?, expr(&loop_.expr, depth)?, block(&loop_.body, depth)?)),
        Stmt::Expr(Expr::If(branch), None) if branch.attrs.is_empty() => {
            let arm = match branch.then_branch.stmts.as_slice() {
                [statement @ Stmt::Expr(Expr::Return(_), Some(_))] if branch.else_branch.is_none() =>
                    format!("{{ {} }}", render_statement(statement, depth)?),
                _ => block(&branch.then_branch, depth)?,
            };
            let tail = match branch.else_branch.as_ref().map(|(_, expr)| expr.as_ref()) {
                None => String::new(),
                Some(other @ (Expr::Block(_) | Expr::If(_))) =>
                    format!(" else {}", expr(other, depth)?),
                _ => return Err(invalid("expected a named compound else block")),
            };
            Ok(format!("if {} {arm}{tail}", expr(&branch.cond, depth)?))
        }
        Stmt::Expr(Expr::Return(output), Some(_)) if output.attrs.is_empty() => {
            let output = output.expr.as_ref().ok_or_else(|| invalid("missing compound result"))?;
            Ok(format!("return {};", expr(output, depth)?))
        }
        Stmt::Expr(Expr::Assign(update), Some(_)) if update.attrs.is_empty() =>
            Ok(format!("{} = {};", expr(&update.left, depth)?, expr(&update.right, depth)?)),
        Stmt::Expr(value @ (Expr::Binary(_) | Expr::Unsafe(_) | Expr::Block(_)), Some(_)) =>
            Ok(format!("{};", expr(value, depth)?)),
        Stmt::Expr(value, Some(_)) if discarded_try(value) =>
            Ok(format!("{};", expr(value, depth)?)),
        Stmt::Expr(value, Some(_)) if matches!(
            crate::canonical_ast::byte_expression_source::unparenthesized(value),
            Expr::Call(_) | Expr::Closure(_) | Expr::Break(_) | Expr::Continue(_) | Expr::Return(_)
        ) => Ok(format!("{};", expr(value, depth)?)),
        Stmt::Expr(value, None) => expr(value, depth),
        _ => Err(invalid("unsupported named compound statement")),
    }
}

fn render_match(branch: &syn::ExprMatch, depth: usize, expanded: bool) -> Result<String> {
    let arm_depth = depth + usize::from(expanded);
    let arms = branch.arms.iter().map(|arm| {
        if !arm.attrs.is_empty() {
            return Err(invalid("unsupported named compound match arm"));
        }
        let guard = arm.guard.as_ref().map(|(_, condition)| {
            expr(condition, arm_depth).map(|text| format!(" if {text}"))
        }).transpose()?.unwrap_or_default();
        Ok(format!("{}{guard} => {}", pattern(&arm.pat)?, expr(&arm.body, arm_depth)?))
    }).collect::<Result<Vec<_>>>()?;
    let selector = expr(&branch.expr, depth)?;
    if expanded {
        let indent = "    ".repeat(depth);
        let lines = arms.iter().map(|arm| format!("{indent}    {arm},\n")).collect::<String>();
        Ok(format!("match {selector} {{\n{lines}{indent}}}"))
    } else {
        Ok(format!("match {selector} {{ {} }}", arms.join(", ")))
    }
}

/// Preserve the multiline tail-match layout of existing named records.
pub(super) fn expanded_tail(block: &Block) -> Result<String> {
    let [prefix @ .., Stmt::Expr(Expr::Match(branch), None)] = block.stmts.as_slice() else {
        return Err(invalid("missing tail match"));
    };
    if !branch.attrs.is_empty() {
        return Err(invalid("unexpected match attributes"));
    }
    let mut text = String::from("{\n");
    for stmt in prefix {
        text.push_str(&format!("    {}\n", render_statement(stmt, 1)?));
    }
    text.push_str(&format!("    {}\n}}", render_match(branch, 1, true)?));
    Ok(text)
}

fn expr(expr_: &Expr, depth: usize) -> Result<String> {
    match expr_ {
        Expr::Unsafe(value) if value.attrs.is_empty() => Ok(format!("unsafe {}", block(&value.block, depth)?)),
        Expr::Loop(value) if value.attrs.is_empty() => {
            let label = value.label.as_ref().map(|label| format!("{}: ", label.name)).unwrap_or_default();
            Ok(format!("{label}loop {}", block(&value.body, depth)?))
        }
        Expr::Break(value) if value.attrs.is_empty() => {
            let label = value.label.as_ref().map(|name| format!(" {name}")).unwrap_or_default();
            let result = value.expr.as_ref().map(|v| expr(v, depth).map(|v| format!(" {v}"))).transpose()?.unwrap_or_default();
            Ok(format!("break{label}{result}"))
        }
        Expr::Continue(value) if value.attrs.is_empty() =>
            Ok(value.label.as_ref().map(|name| format!("continue {name}")).unwrap_or_else(|| "continue".into())),
        Expr::Closure(value) if value.attrs.is_empty() && value.lifetimes.is_none()
            && value.constness.is_none() && value.movability.is_none() && value.asyncness.is_none() => {
            let args = value.inputs.iter().map(|arg| match arg {
                Pat::Type(typed) if typed.attrs.is_empty() && matches!(&*typed.pat, Pat::Ident(id)
                    if id.by_ref.is_none() && id.mutability.is_none() && id.subpat.is_none()) =>
                    Ok(format!("{}: {}", pattern(&typed.pat)?, annotation(&typed.ty, depth)?)),
                _ => pattern(arg),
            }).collect::<Result<Vec<_>>>()?;
            let result = match &value.output {
                syn::ReturnType::Default => String::new(),
                syn::ReturnType::Type(_, ty) => format!(" -> {}", annotation(ty, depth)?),
            };
            let capture = if value.capture.is_some() { "move " } else { "" };
            Ok(format!("{capture}|{}|{result} {}", args.join(", "), expr(&value.body, depth)?))
        }
        Expr::Lit(syn::ExprLit { attrs, lit: Lit::Float(value) }) if attrs.is_empty() => Ok(value.to_string()),
        Expr::Lit(syn::ExprLit { attrs, lit: Lit::CStr(value) }) if attrs.is_empty() => {
            super::c_literal_bytes(value)?;
            Ok(value.token().to_string())
        }
        Expr::Unary(value) if value.attrs.is_empty() && matches!(value.op, syn::UnOp::Neg(_)) =>
            Ok(format!("-{}", expr(&value.expr, depth)?)),
        Expr::Path(value) if value.attrs.is_empty() && value.qself.is_none() => name(&value.path),
        Expr::Lit(syn::ExprLit { attrs, lit: Lit::Int(value) }) if attrs.is_empty() => Ok(value.to_string()),
        Expr::Lit(syn::ExprLit { attrs, lit: Lit::Bool(value) }) if attrs.is_empty() => Ok(value.value.to_string()),
        Expr::Lit(syn::ExprLit { attrs, lit: Lit::Byte(value) })
            if attrs.is_empty() && value.suffix().is_empty() =>
            Ok(proc_macro2::Literal::byte_character(value.value()).to_string()),
        Expr::Lit(syn::ExprLit { attrs, lit: Lit::ByteStr(value) })
            if attrs.is_empty() && value.suffix().is_empty() =>
            Ok(proc_macro2::Literal::byte_string(&value.value()).to_string()),
        Expr::Lit(syn::ExprLit { attrs, lit: Lit::Str(value) }) if attrs.is_empty() && value.suffix().is_empty() =>
            Ok(proc_macro2::Literal::string(&value.value()).to_string()),
        Expr::Block(value) if value.attrs.is_empty() => {
            let label = value.label.as_ref().map(|label| format!("{}: ", label.name)).unwrap_or_default();
            Ok(format!("{label}{}", block(&value.block, depth)?))
        }
        Expr::If(value) if value.attrs.is_empty() => {
            let condition = expr(&value.cond, depth)?;
            let then = block(&value.then_branch, depth)?;
            let otherwise = value.else_branch.as_ref().map(|(_, alternative)| {
                match alternative.as_ref() {
                    Expr::Block(_) | Expr::If(_) => expr(alternative, depth).map(|arm| format!(" else {arm}")),
                    _ => Err(invalid("expected a named compound else block")),
                }
            }).transpose()?.unwrap_or_default();
            Ok(format!("if {condition} {then}{otherwise}"))
        }
        Expr::Return(value) if value.attrs.is_empty() => {
            let result = value.expr.as_ref().ok_or_else(|| invalid("missing compound result"))?;
            Ok(format!("return {}", expr(result, depth)?))
        }
        Expr::Tuple(value) if value.attrs.is_empty() => {
            let items = value.elems.iter().map(|item| expr(item, depth)).collect::<Result<Vec<_>>>()?;
            Ok(tuple(&items))
        }
        Expr::Let(value) if value.attrs.is_empty() =>
            Ok(format!("let {} = {}", pattern(&value.pat)?, expr(&value.expr, depth)?)),
        Expr::Try(value) if value.attrs.is_empty() =>
            Ok(format!("{}?", expr(&value.expr, depth)?)),
        Expr::Match(branch) if branch.attrs.is_empty() => {
            let expanded = branch.arms.iter().any(|arm| {
                arm.guard.is_some() || matches!(&*arm.body, Expr::Block(_) | Expr::If(_))
            });
            render_match(branch, depth, expanded)
        }
        Expr::Await(wait) if wait.attrs.is_empty() && matches!(wait.base.as_ref(), Expr::Call(_) | Expr::Path(_)) =>
            Ok(format!("{}.await", expr(&wait.base, depth)?)),
        Expr::Call(value) if value.attrs.is_empty() => {
            let operands = value.args.iter().map(|value| expr(value, depth)).collect::<Result<Vec<_>>>()?;
            Ok(format!("{}({})", expr(&value.func, depth)?, operands.join(", ")))
        }
        Expr::MethodCall(value) if value.attrs.is_empty() && value.turbofish.is_none() => {
            let operands = value.args.iter().map(|arg| expr(arg, depth)).collect::<Result<Vec<_>>>()?;
            Ok(format!("{}.{}({})", expr(&value.receiver, depth)?, value.method, operands.join(", ")))
        }
        Expr::Field(value) if value.attrs.is_empty() => {
            let member = match &value.member {
                syn::Member::Named(field) => field.to_string(),
                syn::Member::Unnamed(index) => index.index.to_string(),
            };
            Ok(format!("{}.{member}", expr(&value.base, depth)?))
        }
        Expr::Struct(value) if value.attrs.is_empty() && value.qself.is_none() && value.rest.is_none() => {
            let fields = value.fields.iter().map(|field| {
                let syn::Member::Named(member) = &field.member else {
                    return Err(invalid("expected a named record initializer"));
                };
                if !field.attrs.is_empty() {
                    return Err(invalid("unexpected record field attributes"));
                }
                if field.colon_token.is_none() {
                    if expr(&field.expr, depth)? != member.to_string() {
                        return Err(invalid("inconsistent record shorthand"));
                    }
                    return Ok(member.to_string());
                }
                Ok(format!("{member}: {}", expr(&field.expr, depth)?))
            }).collect::<Result<Vec<_>>>()?;
            Ok(format!("{} {{ {} }}", name(&value.path)?, fields.join(", ")))
        }
        Expr::Cast(value) if value.attrs.is_empty() => {
            let Type::Path(ty) = value.ty.as_ref() else {
                return Err(invalid("expected a named cast type"));
            };
            if ty.qself.is_some() {
                return Err(invalid("expected a named cast type"));
            }
            Ok(format!("{} as {}", expr(&value.expr, depth)?, name(&ty.path)?))
        }
        Expr::Repeat(value) if value.attrs.is_empty() =>
            Ok(format!("[{}; {}]", expr(&value.expr, depth)?, expr(&value.len, depth)?)),
        Expr::Array(value) if value.attrs.is_empty() => {
            let elements = value.elems.iter().map(|value| expr(value, depth)).collect::<Result<Vec<_>>>()?;
            Ok(format!("[{}]", elements.join(", ")))
        }
        Expr::Reference(value) if value.attrs.is_empty() => {
            let mode = if value.mutability.is_some() { "mut " } else { "" };
            Ok(format!("&{mode}{}", expr(&value.expr, depth)?))
        }
        Expr::Unary(value) if value.attrs.is_empty() && matches!(value.op, syn::UnOp::Not(_)) =>
            Ok(format!("!{}", expr(&value.expr, depth)?)),
        Expr::Unary(value) if value.attrs.is_empty() && matches!(value.op, syn::UnOp::Deref(_)) =>
            Ok(format!("*{}", expr(&value.expr, depth)?)),
        Expr::Paren(value) if value.attrs.is_empty() => Ok(format!("({})", expr(&value.expr, depth)?)),
        Expr::Range(value) if value.attrs.is_empty() && matches!(value.limits, syn::RangeLimits::HalfOpen(_)) => {
            let start = value.start.as_deref().map(|value| expr(value, depth)).transpose()?.unwrap_or_default();
            let end = value.end.as_deref().map(|value| expr(value, depth)).transpose()?.unwrap_or_default();
            Ok(format!("{start}..{end}"))
        }
        Expr::Index(value) if value.attrs.is_empty() =>
            Ok(format!("{}[{}]", expr(&value.expr, depth)?, expr(&value.index, depth)?)),
        Expr::Binary(value) if value.attrs.is_empty() => {
            let operator = match value.op {
                BinOp::Add(_) => "+",
                BinOp::Sub(_) => "-",
                BinOp::Mul(_) => "*",
                BinOp::AddAssign(_) => "+=",
                BinOp::SubAssign(_) => "-=",
                BinOp::DivAssign(_) => "/=",
                BinOp::Rem(_) => "%",
                BinOp::BitAnd(_) => "&",
                BinOp::BitOr(_) => "|",
                BinOp::BitXor(_) => "^",
                BinOp::Shl(_) => "<<",
                BinOp::Shr(_) => ">>",
                BinOp::BitOrAssign(_) => "|=",
                BinOp::Div(_) => "/",
                BinOp::And(_) => "&&",
                BinOp::Or(_) => "||",
                BinOp::Lt(_) => "<",
                BinOp::Gt(_) => ">",
                BinOp::Ge(_) => ">=",
                BinOp::Eq(_) => "==",
                BinOp::Ne(_) => "!=",
                BinOp::Le(_) => "<=",
                _ => return Err(invalid("unsupported named compound operator")),
            };
            Ok(format!("{} {operator} {}", expr(&value.left, depth)?, expr(&value.right, depth)?))
        }
        _ => Err(invalid("unsupported named compound expression")),
    }
}

fn pattern(value: &Pat) -> Result<String> {
    match value {
        Pat::Ident(binding) if binding.attrs.is_empty() && binding.by_ref.is_none() => {
            let mode = if binding.mutability.is_some() { "mut " } else { "" };
            let sub = binding.subpat.as_ref().map(|(_, pat)| pattern(pat).map(|p| format!(" @ {p}")))
                .transpose()?.unwrap_or_default();
            Ok(format!("{mode}{}{sub}", binding.ident))
        }
        Pat::Paren(value) if value.attrs.is_empty() => Ok(format!("({})", pattern(&value.pat)?)),
        Pat::Slice(slice) if slice.attrs.is_empty() => {
            let items = slice.elems.iter().map(pattern).collect::<Result<Vec<_>>>()?;
            Ok(format!("[{}]", items.join(", ")))
        }
        Pat::Rest(rest) if rest.attrs.is_empty() => Ok("..".into()),
        Pat::Reference(reference) if reference.attrs.is_empty() && reference.mutability.is_none() =>
            Ok(format!("&{}", pattern(&reference.pat)?)),
        Pat::Path(path) if path.attrs.is_empty() && path.qself.is_none() => name(&path.path),
        Pat::Range(range) if range.attrs.is_empty() && matches!(range.limits, syn::RangeLimits::Closed(_)) => {
            let (Some(start), Some(end)) = (&range.start, &range.end) else {
                return Err(invalid("expected closed pattern bounds"));
            };
            Ok(format!("{}..={}", expr(start, 0)?, expr(end, 0)?))
        }
        Pat::Wild(wildcard) if wildcard.attrs.is_empty() => Ok("_".into()),
        Pat::Lit(value) if value.attrs.is_empty() => match &value.lit {
            Lit::Int(value) => Ok(value.to_string()),
            Lit::ByteStr(value) if value.suffix().is_empty() =>
                Ok(proc_macro2::Literal::byte_string(&value.value()).to_string()),
            Lit::Bool(value) => Ok(value.value.to_string()),
            Lit::Byte(value) if value.suffix().is_empty() =>
                Ok(proc_macro2::Literal::byte_character(value.value()).to_string()),
            _ => Err(invalid("unsupported named compound literal pattern")),
        },
        Pat::Tuple(tuple_pattern) if tuple_pattern.attrs.is_empty() => {
            let items = tuple_pattern.elems.iter().map(pattern).collect::<Result<Vec<_>>>()?;
            Ok(tuple(&items))
        }
        Pat::Or(alternatives) if alternatives.attrs.is_empty() && alternatives.leading_vert.is_none() =>
            Ok(alternatives.cases.iter().map(pattern).collect::<Result<Vec<_>>>()?.join(" | ")),
        Pat::TupleStruct(tuple) if tuple.attrs.is_empty() && tuple.qself.is_none() => {
            let items = tuple.elems.iter().map(pattern).collect::<Result<Vec<_>>>()?;
            Ok(format!("{}({})", name(&tuple.path)?, items.join(", ")))
        }
        _ => Err(invalid("unsupported named compound pattern")),
    }
}

fn tuple(items: &[String]) -> String {
    match items {
        [item] => format!("({item},)"),
        _ => format!("({})", items.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_renderer_patterns_round_trip_with_exact_compound_text() {
        let source = r#"{
            if slice::len(input) < 9 { return stdlib::to_vec(b""); }
            let header = match (helper, input[3]) {
                (true, 0) => &b"helper\n"[..],
                (false, _) => &b"scalar\n"[..],
                (true, _) => &b"helper parameters\n"[..],
            };
            let mut output: Vec<u8> = stdlib::to_vec(header);
            let mut index: USize = 0;
            while index < count {
                let offset = 4 + index * 5;
                match input[offset] {
                    b'a' | b'A' if index < 255 => {
                        stdlib::extend_from_slice(output, b"array");
                    }
                    _ => return stdlib::to_vec(b""),
                }
                index += 1;
            }
            output
        }"#;
        let expected = r#"{
    if slice::len(input) < 9 { return stdlib::to_vec(b""); }
    let header = match (helper, input[3]) { (true, 0) => &b"helper\n"[..], (false, _) => &b"scalar\n"[..], (true, _) => &b"helper parameters\n"[..] };
    let mut output: Vec<u8> = stdlib::to_vec(header);
    let mut index: USize = 0;
    while index < count {
        let offset = 4 + index * 5;
        match input[offset] {
            b'a' | b'A' if index < 255 => {
                stdlib::extend_from_slice(output, b"array");
            },
            _ => return stdlib::to_vec(b""),
        }
        index += 1;
    }
    output
}"#;
        assert_eq!(render(&parse(source).unwrap()).unwrap(), expected);
        assert!(check_canonical(&parse(expected).unwrap(), expected).is_ok());
        assert!(check_canonical(&parse(source).unwrap(), source).is_err());
    }

    #[test]
    fn ungrouped_text_preserves_operator_nesting() {
        for body in ["(a + b) * c", "a - (b - c)", "(a || b) && c", "!(a && b)"] {
            let grouped = parse_ungrouped(&format!("{{ (({body})) }}")).unwrap();
            assert_eq!(render(&grouped).unwrap(), format!("{{\n    {body}\n}}"));
        }
        for text in ["{ a = (b = c); }", "{ (a = b) = c; }", "{ #[attr] (a + b) * c }"] {
            assert!(render(&parse_ungrouped(text).unwrap()).is_err());
        }
    }

    #[test]
    fn compound_literal_patterns_remain_limited() {
        let original = "{\n    match value { (0, Some(b'a' | b'A')) => 1, _ => 0 }\n}";
        assert_eq!(render(&parse(original).unwrap()).unwrap(), original);
        let unsupported = r#"{ match ("a", 0) { ("a", 0) => 1, _ => 0 } }"#;
        assert!(render(&parse(unsupported).unwrap()).is_err());
    }
}

#[test]
fn c_literal_source_checks_spelling_and_exact_terminated_bytes() {
    for (source, bytes) in [
        (r#"c"/bin/sh""#, &b"/bin/sh\0"[..]),
        (r#"c"\x2fbin/sh""#, &b"/bin/sh\0"[..]),
        (r#"c"\xff""#, &b"\xff\0"[..]),
        (r#"c"""#, &b"\0"[..]),
    ] {
        let value = syn::parse_str::<syn::LitCStr>(source).unwrap();
        assert_eq!(super::c_literal_bytes(&value).unwrap().as_bytes_with_nul(), bytes);
        let body = parse(&format!("{{ let path = {source}; return 0; }}")).unwrap();
        let text = render(&body).unwrap();
        assert!(text.contains(source));
        check_canonical(&parse(&text).unwrap(), &text).unwrap();
    }
    for source in [r#"c"a\0b""#, r#"c"a\x00""#, r#"c"é""#, r#"c"a"tag"#] {
        assert!(syn::parse_str::<syn::LitCStr>(source).ok()
            .and_then(|v| super::c_literal_bytes(&v).ok()).is_none(), "{source}");
    }
}
