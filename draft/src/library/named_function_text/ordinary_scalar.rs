//! The stored, closed, pure scalar subset of the named scalar IR.
use super::*;
use crate::canonical_ast::{
    DirectCall, ScalarCallCatalog, ScalarCallSignature, ScalarConstant, ScalarConstantCatalog, ScalarPackageCallCatalog,
};
use serde_json::json;
use syn::{BinOp, Block, Expr, Lit, Pat, Stmt, UnOp};

/// Normalize the structured Change Set shorthand to the source stored in SPG.
pub fn render(value: &Value) -> Result<String> {
    render_body(value, false, false)
}

pub(super) fn render_named(value: &Value, ast: &Value) -> Result<String> {
    render_body(value, true, crate::target_word::uses_words(ast))
}

fn render_body(value: &Value, packages: bool, words: bool) -> Result<String> {
    fn expr(value: &Value, packages: bool) -> Result<String> {
        match value.as_array().map(Vec::as_slice) {
            Some([tag, condition, yes, no]) if packages && tag == "value_if" =>
                Ok(format!("(if {} {{ {} }} else {{ {} }})",
                    expr(condition, packages)?, expr(yes, packages)?, expr(no, packages)?)),
            Some([tag, elements]) if packages && tag == "array" => {
                let elements = elements.as_array().ok_or_else(|| invalid("expected array elements"))?;
                let values = elements.iter().map(|value| expr(value, packages)).collect::<Result<Vec<_>>>()?;
                Ok(format!("[{}]", values.join(", ")))
            }
            Some([tag, name]) if packages && tag == "len" =>
                Ok(format!("{}({})", crate::primitive::SEQUENCE_LENGTH,
                    expr(&json!(["var", name]), packages)?)),
            Some([tag, name, index]) if packages && tag == "index" =>
                Ok(format!("{}[{}]", expr(&json!(["var", name]), packages)?, expr(index, packages)?)),
            Some([tag, literal])
                if (tag == "i64" && literal.is_i64()) || (tag == "bool" && literal.is_boolean()) =>
            {
                Ok(literal.to_string())
            }
            Some([tag, value])
                if (matches!(tag.as_str(), Some("i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64"))
                    || packages && tag == "usize") && (value.is_i64() || value.is_u64()) =>
            {
                Ok(format!("{value}{}", tag.as_str().unwrap()))
            }
            Some([tag, name]) if tag == "var" => {
                let name = name
                    .as_str()
                    .ok_or_else(|| invalid("missing local name"))?;
                syn::parse_str::<syn::Ident>(name).map_err(|error| invalid(error.to_string()))?;
                Ok(name.to_owned())
            }
            Some([tag, operand]) if packages && tag == "not" => {
                Ok(format!("(!{})", expr(operand, packages)?))
            }
            Some([tag, op, left, right])
                if tag == "bin"
                    && ((packages && matches!(op.as_str(), Some("&&" | "||"))) || matches!(
                        op.as_str(),
                        Some("+" | "-" | "*" | "/" | "==" | "!=" | "<" | "<=" | ">" | ">=")
                    )) =>
            {
                Ok(format!(
                    "({} {} {})",
                    expr(left, packages)?,
                    op.as_str().unwrap(),
                    expr(right, packages)?
                ))
            }
            Some([tag, target, mode, _, _, operand])
                if packages && tag == "integer_conversion" && mode == "proof" =>
            {
                let name = integer_type_name(target.as_str().ok_or_else(|| invalid("missing conversion type"))?)?;
                Ok(format!("({} as {name})", expr(operand, packages)?))
            }
            _ if value.is_object() => {
                let (callee, mut arguments) = if packages && value.get("package_call").is_some() {
                    let reference: PackageCall = serde_json::from_value(value["package_call"].clone())?;
                    reference.validate()?;
                    (reference.qualified_interface.replace('.', "::"), Vec::new())
                } else {
                    let callee = value["callee_impl_hash"]
                        .as_str().ok_or_else(|| invalid("missing callee identity"))?;
                    let contract = value["required_contract_hash"]
                        .as_str().ok_or_else(|| invalid("missing required contract identity"))?;
                    ("call".into(), vec![format!("{callee:?}"), format!("{contract:?}")])
                };
                for argument in value["arguments"].as_array().ok_or_else(|| invalid("missing call arguments"))? {
                    arguments.push(expr(argument, packages)?);
                }
                Ok(format!("{callee}({})", arguments.join(", ")))
            }
            _ => Err(invalid("invalid scalar expression")),
        }
    }
    fn block(value: &Value, allow_empty: bool, packages: bool, words: bool) -> Result<String> {
        let items = value
            .as_array()
            .filter(|items| allow_empty || !items.is_empty())
            .ok_or_else(|| invalid("expected a nonempty scalar body"))?;
        let mut statements = Vec::new();
        for item in items {
            let statement = match item.as_array().map(Vec::as_slice) {
                Some([tag, name, index, value]) if packages && tag == "store" => {
                    let place = expr(&json!(["index", name, index]), packages)?;
                    format!("{place} = {};", expr(value, packages)?)
                }
                Some([tag, name, value]) if packages && tag == "assign" => {
                    let name = expr(&json!(["var", name]), packages)?;
                    format!("{name} = {};", expr(value, packages)?)
                }
                Some([tag, name, value]) if packages && (tag == "let_bool" || tag == "let_mut_bool") => {
                    let mutable = if tag == "let_mut_bool" { "mut " } else { "" };
                    let name = expr(&json!(["var", name]), packages)?;
                    format!("let {mutable}{name}: Bool = {};", expr(value, packages)?)
                }
                Some([tag, name, value]) if tag == "let" || (packages && tag == "let_mut") => {
                    let mutable = if tag == "let_mut" { "mut " } else { "" };
                    let name = expr(&json!(["var", name]), packages)?;
                    if let Some([tag, target, mode, _, _, operand]) =
                        value.as_array().map(Vec::as_slice).filter(|_| packages)
                    {
                        // A typed local with a cast initializer denotes one matching
                        // conversion. Keep both casts explicit when they are nested.
                        let nested = operand.get(0).is_some_and(|kind| kind == "integer_conversion");
                        if (words || nested) && tag == "integer_conversion" && mode == "proof"
                            && target != "iword" && target != "uword"
                        {
                            format!("let {mutable}{name} = {};", expr(value, packages)?)
                        } else if tag == "integer_conversion" {
                            let spelling = integer_type_name(target.as_str().ok_or_else(|| invalid("missing conversion type"))?)?;
                            let operand = expr(operand, packages)?;
                            let initializer = match mode.as_str() {
                                Some("proof") if target == "iword" || target == "uword" => format!("{operand} as {spelling}"),
                                Some("proof") => operand,
                                Some("runtime") if target == "u8" => format!("narrow_u8({operand})"),
                                Some("disable") if target == "u8" => {
                                    return Err(invalid("narrow_u8 requires a range check"));
                                }
                                Some(mode @ ("runtime" | "disable")) if target != "usize" => {
                                    format!("narrow_{}({operand}, {mode})", target.as_str().unwrap())
                                }
                                _ => return Err(invalid("unsupported named conversion policy")),
                            };
                            format!("let {mutable}{name}: {spelling} = {initializer};")
                        } else {
                            format!("let {mutable}{name} = {};", expr(value, packages)?)
                        }
                    } else {
                        format!("let {mutable}{name} = {};", expr(value, packages)?)
                    }
                }
                Some([tag, value]) if tag == "return" => format!("return {};", expr(value, packages)?),
                Some([tag, name]) if tag == "fail" => {
                    let name = name
                        .as_str()
                        .ok_or_else(|| invalid("missing error label"))?;
                    format!("return builtin__fail({name:?});")
                }
                Some([tag, name, iterator, body]) if packages && tag == "for" => {
                    let name = name.as_str().ok_or_else(|| invalid("expected traversal pattern"))?;
                    format!("for {name} in {} {}", expr(iterator, packages)?, block(body, false, packages, words)?)
                }
                Some([tag, condition, body]) if packages && tag == "while" =>
                    format!("while {} {}", expr(condition, packages)?, block(body, false, packages, words)?),
                Some([tag]) if packages && (tag == "break" || tag == "continue") =>
                    format!("{};", tag.as_str().unwrap()),
                Some([tag, condition, yes, no]) if tag == "if" => {
                    let tail = if no.as_array().is_some_and(Vec::is_empty) {
                        String::new()
                    } else {
                        format!(" else {}", block(no, false, packages, words)?)
                    };
                    format!("if {} {}{tail}", expr(condition, packages)?, block(yes, false, packages, words)?)
                }
                _ => return Err(invalid("invalid scalar statement")),
            };
            statements.push(statement);
        }
        Ok(format!("{{ {} }}", statements.join(" ")))
    }
    block(value, false, packages, words)
}

fn body_signature(mut signature: FunctionSignature) -> Result<FunctionSignature> {
    // Entry bodies project their status as i32. Keep ExitStatus in the
    // stored signature and use I32 only to recover the body projection.
    if signature.typed["result"] == "ExitStatus" {
        signature.typed["result"] = json!("I32");
    }
    // The prototype retains all qualifiers. Only the scalar body projection
    // needs the parameter and result types, exactly as during authoring.
    let fields = signature.typed.as_object_mut().ok_or_else(|| invalid("missing scalar prototype"))?;
    fields.remove("callable_kind");
    fields.remove("safety");
    signature.into_unified_scalar()
}

pub(super) fn signature_text(signature: &FunctionSignature) -> Result<String> {
    body_signature(signature.clone())?;
    crate::function_signature_text(&signature.typed)
}

pub(crate) fn stored_signature(text: &str) -> Result<FunctionSignature> {
    let manifest = crate::Manifest {
        language_version:crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest:crate::language_component_registry_digest(),
        dependencies:Default::default(),
    };
    let signature = crate::parse_function_signature(&manifest, text)?;
    if crate::function_signature_text(&signature.typed)? != text {
        return Err(invalid("noncanonical stored scalar signature"));
    }
    Ok(signature)
}

pub(super) fn parse_signature(text: &str) -> Result<(Vec<(String, ScalarType)>, ScalarType)> {
    parameter_types(stored_signature(text)?)
}

fn parameter_types(signature: FunctionSignature) -> Result<(Vec<(String, ScalarType)>, ScalarType)> {
    let typed = body_signature(signature)?.typed;
    let parameters = typed["params"].as_array().unwrap().iter().map(|parameter| {
        let name = parameter[0].as_str().unwrap();
        if crate::canonical_ast::lexical::binding_ident(name).is_none() {
            return Err(invalid("expected a scalar parameter name"));
        }
        Ok((name.to_owned(), serde_json::from_value(parameter[1].clone())?))
    }).collect::<Result<Vec<_>>>()?;
    Ok((parameters, serde_json::from_value(typed["result"].clone())?))
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ScalarReference {
    Constant { reference: ScalarConstant, ty: ScalarType },
    NominalDirect { reference: DirectCall, parameters: Vec<String>, result: String },
    FloatDirect { reference: DirectCall, signature: crate::canonical_ast::FloatCallSignature },
    FloatPackage { reference: PackageCall, signature: crate::canonical_ast::FloatCallSignature },
    Direct { reference: DirectCall, signature: ScalarCallSignature },
    RecordPackage { reference: PackageCall, #[serde(deserialize_with = "super::record_sum::calls::wire_signature")] signature: crate::canonical_ast::RecordCallSignature },
    RecordDirect { reference: DirectCall, #[serde(deserialize_with = "super::record_sum::calls::wire_signature")] signature: crate::canonical_ast::RecordCallSignature },
    LayoutSize { declaration_hash: String, reference: crate::canonical_ast::ExactLayoutQuery },
    Package { reference: PackageCall, signature: ScalarCallSignature },
}

/// Retain each typed reference once. The AST still commits to every
/// occurrence and the original operand order.
pub(super) fn references(body: &Value) -> Result<Vec<ScalarReference>> {
    fn collect(node: &Value, references: &mut BTreeMap<String, ScalarReference>) -> Result<()> {
        if let Some(array) = node.as_array() {
            for child in array { collect(child, references)?; }
        }
        if let Some(object) = node.as_object() {
            let reference = match node["kind"].as_str() {
                Some("constant") => Some(serde_json::from_value(node.clone())?),
                Some("float_direct_call") => Some(ScalarReference::FloatDirect {
                    reference: serde_json::from_value(node["reference"].clone())?,
                    signature: serde_json::from_value(node["signature"].clone())?,
                }),
                Some("direct_call") => Some(ScalarReference::Direct {
                    reference: serde_json::from_value(node["reference"].clone())?,
                    signature: serde_json::from_value(node["signature"].clone())?,
                }),
                Some("package_call") if node["signature"].get("floating").is_some() => Some(ScalarReference::FloatPackage {
                    reference: serde_json::from_value(node["reference"].clone())?,
                    signature: serde_json::from_value(node["signature"]["floating"].clone())?,
                }),
                Some("package_call") => Some(ScalarReference::Package {
                    reference: serde_json::from_value(node["reference"].clone())?,
                    signature: serde_json::from_value(node["signature"].clone())?,
                }),
                _ => None,
            };
            if let Some(reference) = reference {
                references.insert(serde_json::to_string(&reference)?, reference);
            }
            for child in object.values() { collect(child, references)?; }
        }
        Ok(())
    }
    let mut found = BTreeMap::new();
    collect(body, &mut found)?;
    Ok(found.into_values().collect())
}

pub(super) fn replay(signature: &str, text: &str, retained: &[ScalarReference]) -> Result<Value> {
    let signature = stored_signature(signature)?;
    let kind = signature.callable_kind();
    let (parameters, result) = parameter_types(signature)?;
    let block: Block = syn::parse_str(text).map_err(|error| invalid(error.to_string()))?;
    let mut direct = ScalarCallCatalog::new();
    let mut packages = ScalarPackageCallCatalog::new();
    let mut constants = ScalarConstantCatalog::new();
    let mut paths = BTreeMap::new();
    for entry in retained {
        match entry {
            ScalarReference::Constant { reference, ty } => {
                if kind != crate::CallableKind::Synchronous {
                    return Err(invalid("scalar constant requires a synchronous body"));
                }
                reference.validate(*ty)?;
                if constants.insert(reference.constant_hash.clone(), *ty).is_some() {
                    return Err(invalid("duplicate named scalar constant reference"));
                }
            }
            ScalarReference::Direct { reference, signature } => {
                reference.validate()?;
                let key = (reference.impl_hash.clone(), reference.required_contract_hash.clone());
                if direct.insert(key, signature.clone()).is_some() {
                    return Err(invalid("duplicate named scalar direct reference"));
                }
            }
            ScalarReference::LayoutSize { .. } => {
                return Err(invalid("layout size reference requires its exact named query"));
            }
            ScalarReference::FloatDirect { .. } | ScalarReference::FloatPackage { .. } => return Err(invalid("floating call requires a typed floating body")),
            ScalarReference::NominalDirect { .. } | ScalarReference::RecordDirect { .. } | ScalarReference::RecordPackage { .. } => {
                return Err(invalid("record direct reference requires its typed composition"));
            }
            ScalarReference::Package { reference, signature } => {
                reference.validate()?;
                // Source separators select the path. The reference keeps the
                // provider's exact spelling for both hashes and publication.
                let name = reference.qualified_interface.replace("::", ".");
                if paths.insert(name, reference).is_some() {
                    return Err(invalid("ambiguous named scalar package reference"));
                }
                packages.insert(reference.clone(), signature.clone());
            }
        }
    }
    let ir = json!(statements(&block, &paths)?);
    let body = crate::canonical_ast::project_scalar_ir_with_constants(
        &parameters, result, &ir, &direct, &packages, &BTreeMap::new(), &constants,
    )?;
    let ast = serde_json::to_value(AstEnvelope { encoding_version: crate::canonical_ast::AST_ENCODING_VERSION, body })?;
    if render_named(&ir, &ast)? != text {
        return Err(invalid("noncanonical ordinary scalar body text"));
    }
    if references(&ast)? != retained {
        return Err(invalid("noncanonical or unused named scalar reference"));
    }
    Ok(ast)
}

pub(super) type PackagePaths<'a> = BTreeMap<String, &'a PackageCall>;

pub(super) fn statements(block: &Block, paths: &PackagePaths<'_>) -> Result<Vec<Value>> {
    statement_ir(block, paths, false)
}

pub(super) fn statement_ir(block: &Block, paths: &PackagePaths<'_>, counted: bool) -> Result<Vec<Value>> {
    block.stmts.iter().map(|statement| {
        match statement {
            Stmt::Expr(Expr::ForLoop(f), None) if !counted && f.label.is_none() && f.attrs.is_empty() => {
                let name = match f.pat.as_ref() {
                    Pat::Ident(p) if p.attrs.is_empty() && p.by_ref.is_none() && p.mutability.is_none()
                        && p.subpat.is_none()
                        && crate::canonical_ast::lexical::local_binding(&p.ident) => p.ident.to_string(),
                    Pat::Wild(p) if p.attrs.is_empty() => "_".into(),
                    _ => return Err(invalid("expected immutable scalar element or wildcard")),
                };
                Ok(json!(["for", name, expression(&f.expr, paths)?, statement_ir(&f.body, paths, false)?]))
            }
            Stmt::Expr(Expr::While(w), None) if w.label.is_none() && w.attrs.is_empty() =>
                Ok(json!(["while", expression(&w.cond, paths)?, statement_ir(&w.body, paths, counted)?])),
            Stmt::Expr(Expr::Assign(update), Some(_)) if counted => {
                let Expr::Path(path) = update.left.as_ref() else { return Err(invalid("expected counter")); };
                let name = path.path.get_ident().ok_or_else(|| invalid("expected local counter"))?;
                Ok(json!(["assign", name.to_string(), expression(&update.right, paths)?]))
            }
            Stmt::Expr(Expr::Break(b), Some(_)) if b.attrs.is_empty() && b.label.is_none() && b.expr.is_none() =>
                Ok(json!(["break"])),
            Stmt::Expr(Expr::Continue(c), Some(_)) if c.attrs.is_empty() && c.label.is_none() =>
                Ok(json!(["continue"])),
            Stmt::Local(local) if local.attrs.is_empty() => {
                let (pattern, target) = match &local.pat {
                    Pat::Type(pat) if pat.attrs.is_empty() => {
                        let syn::Type::Path(ty) = pat.ty.as_ref() else {
                            return Err(invalid("expected a scalar conversion type"));
                        };
                        let name = ty.path.get_ident().filter(|_| ty.qself.is_none())
                            .ok_or_else(|| invalid("expected a named scalar conversion type"))?;
                        let name = name.to_string();
                        let target = if name == "Bool" { Some("bool") } else { crate::target_word::conversion_tag(&name) }
                            .ok_or_else(|| invalid("unsupported named scalar conversion type"))?;
                        (pat.pat.as_ref(), Some(target))
                    }
                    pat => (pat, None),
                };
                let Pat::Ident(pattern) = pattern else {
                    return Err(invalid("expected a scalar binding"));
                };
                if !pattern.attrs.is_empty() || pattern.by_ref.is_some() || pattern.subpat.is_some()
                    || !crate::canonical_ast::lexical::local_binding(&pattern.ident)
                {
                    return Err(invalid("expected a plain scalar binding"));
                }
                let mutable = pattern.mutability.is_some();
                let init = &local.init.as_ref().filter(|i| i.diverge.is_none())
                    .ok_or_else(|| invalid("expected one scalar initializer"))?.expr;
                let value = match target {
                    Some("bool") => {
                        let tag = if mutable { "let_mut_bool" } else { "let_bool" };
                        return Ok(json!([tag, pattern.ident.to_string(), expression(init, paths)?]));
                    }
                    Some(target) => initializer(init, target, paths)?,
                    None => expression(init, paths)?,
                };
                let tag = if mutable { "let_mut" } else { "let" };
                Ok(json!([tag, pattern.ident.to_string(), value]))
            }
            Stmt::Expr(Expr::Assign(assign), Some(_)) => {
                let place = expression(&assign.left, paths)?;
                if place[0] == "index" {
                    return Ok(json!(["store", place[1], place[2], expression(&assign.right, paths)?]));
                }
                if place[0] != "var" { return Err(invalid("expected named scalar local")); }
                Ok(json!(["assign", place[1], expression(&assign.right, paths)?]))
            }
            Stmt::Expr(Expr::Return(value), Some(_)) => {
                let value = value.expr.as_ref().ok_or_else(|| invalid("missing scalar return value"))?;
                if let Expr::Call(call) = value.as_ref() {
                    if matches!(call.func.as_ref(), Expr::Path(path) if path.path.is_ident("builtin__fail")) {
                        let mut arguments = call.args.iter();
                        let (Some(argument), None) = (arguments.next(), arguments.next()) else {
                            return Err(invalid("expected a single named scalar error label"));
                        };
                        let Expr::Lit(syn::ExprLit { lit: Lit::Str(label), .. }) = argument else {
                            return Err(invalid("expected a literal scalar error label"));
                        };
                        return Ok(json!([ "fail", label.value() ]));
                    }
                }
                Ok(json!([ "return", expression(value, paths)? ]))
            }
            Stmt::Expr(Expr::If(branch), None) => {
                let otherwise = match branch.else_branch.as_ref().map(|(_, value)| value.as_ref()) {
                    None => Vec::new(),
                    Some(Expr::Block(block)) => statement_ir(&block.block, paths, counted)?,
                    _ => return Err(invalid("expected a formatted scalar else block")),
                };
                Ok(json!(["if", expression(&branch.cond, paths)?, statement_ir(&branch.then_branch, paths, counted)?, otherwise]))
            }
            _ => Err(invalid("unsupported named scalar statement")),
        }
    }).collect()
}

fn integer_type_name(tag: &str) -> Result<&'static str> {
    Ok(match tag {
        "i8" => "I8", "i16" => "I16", "i32" => "I32", "i64" => "I64",
        "u8" => "U8", "u16" => "U16", "u32" => "U32", "u64" => "U64",
        "usize" => "USize", "iword" => "IWord", "uword" => "UWord",
        _ => return Err(invalid("unsupported named scalar integer tag")),
    })
}

fn initializer(expr: &Expr, target: &str, paths: &PackagePaths<'_>) -> Result<Value> {
    if matches!(target, "iword" | "uword") && !matches!(expr, Expr::Call(_)) {
        let cast = expression(expr, paths)?;
        if cast[0] != "integer_conversion" || cast[1] != target {
            return Err(invalid("word initializer requires an explicit matching cast"));
        }
        return Ok(cast);
    }
    if let Expr::Call(call) = expr {
        if matches!(call.func.as_ref(), Expr::Path(path)
            if path.path.is_ident(&format!("narrow_{target}")))
        {
            let mut arguments = call.args.iter();
            if target == "u8" {
                let (Some(operand), None) = (arguments.next(), arguments.next()) else {
                    return Err(invalid("expected narrow_u8(value)"));
                };
                return Ok(conversion(target, "runtime", expression(operand, paths)?));
            }
            if let (Some(operand), Some(Expr::Path(mode)), None) =
                (arguments.next(), arguments.next(), arguments.next())
            {
                let policy = mode.path.get_ident().map(ToString::to_string)
                    .filter(|name| matches!(name.as_str(), "runtime" | "disable"))
                    .ok_or_else(|| invalid("invalid named scalar conversion policy"))?;
                return Ok(conversion(target, &policy, expression(operand, paths)?));
            }
            return Err(invalid("invalid named scalar conversion operands"));
        }
    }
    Ok(conversion(target, "proof", expression(expr, paths)?))
}

fn conversion(target: &str, mode: &str, operand: Value) -> Value {
    // Source locations are diagnostics supplied to the IR. Canonical
    // projection deliberately excludes them from semantic identity.
    json!(["integer_conversion", target, mode, 1, 1, operand])
}

fn expression(value: &Expr, paths: &PackagePaths<'_>) -> Result<Value> {
    match value {
        Expr::If(branch) => {
            let (yes, no) = super::scalar_choice(branch).ok_or_else(|| invalid("expected two value branches"))?;
            Ok(json!(["value_if", expression(&branch.cond, paths)?, expression(yes, paths)?, expression(no, paths)?]))
        }
        Expr::Array(array) => Ok(json!(["array",
            array.elems.iter().map(|item| expression(item, paths)).collect::<Result<Vec<_>>>()?])),
        Expr::Index(index) => {
            let base = expression(&index.expr, paths)?;
            if base[0] != "var" { return Err(invalid("expected local array name")); }
            Ok(json!(["index", base[1], expression(&index.index, paths)?]))
        }
        Expr::Paren(value) => expression(&value.expr, paths),
        Expr::Cast(value) if value.attrs.is_empty() => {
            let name = match value.ty.as_ref() {
                syn::Type::Path(path) if path.qself.is_none() => path.path.get_ident(),
                _ => None,
            };
            let target = name.and_then(|name| crate::target_word::conversion_tag(&name.to_string()))
                .ok_or_else(|| invalid("unsupported integer cast"))?;
            Ok(conversion(target, "proof", expression(&value.expr, paths)?))
        }
        Expr::Path(value) if value.qself.is_none() => value.path.get_ident()
            .map(|name| json!(["var", name.to_string()]))
            .ok_or_else(|| invalid("expected a scalar binding name")),
        Expr::Lit(value) => match &value.lit {
            Lit::Bool(literal) => Ok(json!(["bool", literal.value])),
            Lit::Int(literal) => integer(literal, false),
            _ => Err(invalid("unsupported named scalar literal")),
        },
        Expr::Unary(value) if matches!(value.op, UnOp::Not(_)) =>
            Ok(json!(["not", expression(&value.expr, paths)?])),
        Expr::Unary(value) if matches!(value.op, UnOp::Neg(_)) => {
            if let Expr::Lit(syn::ExprLit { lit: Lit::Int(literal), attrs }) =
                crate::canonical_ast::byte_expression_source::unparenthesized(&value.expr)
            {
                if attrs.is_empty() && !literal.suffix().starts_with('u') {
                    return integer(literal, true);
                }
            }
            Err(invalid("expected a signed scalar literal"))
        }
        Expr::Binary(value) => {
            let operator = match value.op {
                BinOp::Add(_) => "+",
                BinOp::Sub(_) => "-",
                BinOp::Mul(_) => "*",
                BinOp::Div(_) => "/",
                BinOp::Eq(_) => "==",
                BinOp::Ne(_) => "!=",
                BinOp::Lt(_) => "<",
                BinOp::Le(_) => "<=",
                BinOp::Gt(_) => ">",
                BinOp::Ge(_) => ">=",
                BinOp::And(_) => "&&",
                BinOp::Or(_) => "||",
                _ => return Err(invalid("unsupported named scalar operator")),
            };
            Ok(json!(["bin", operator, expression(&value.left, paths)?, expression(&value.right, paths)?]))
        }
        Expr::Call(call) => {
            let Expr::Path(callee) = call.func.as_ref() else {
                return Err(invalid("expected a named scalar callee"));
            };
            let mut arguments = call.args.iter();
            if callee.qself.is_none() && callee.attrs.is_empty() && call.attrs.is_empty()
                && callee.path.is_ident(crate::primitive::SEQUENCE_LENGTH) {
                if call.args.len() != 1 { return Err(invalid("expected one array binding")); }
                let base = expression(&call.args[0], paths)?;
                if base[0] != "var" { return Err(invalid("expected local array name")); }
                return Ok(json!(["len", base[1]]));
            }
            if callee.path.is_ident("call") {
                fn hash(argument: Option<&Expr>) -> Result<String> {
                    let Some(Expr::Lit(syn::ExprLit { lit: Lit::Str(value), attrs })) = argument else {
                        return Err(invalid("named scalar direct call requires exact hashes"));
                    };
                    if !attrs.is_empty() || !value.suffix().is_empty() {
                        return Err(invalid("expected plain named scalar call hashes"));
                    }
                    let value = value.value();
                    crate::check_hash(&value)?;
                    Ok(value)
                }
                // The first two operands identify the required direct reference.
                let implementation = hash(arguments.next())?;
                let contract = hash(arguments.next())?;
                return Ok(json!({"callee_impl_hash": implementation, "required_contract_hash": contract,
                    "arguments": arguments.map(|value| expression(value, paths)).collect::<Result<Vec<_>>>()?}));
            }
            let name = plain_qualified_call(callee).ok_or_else(|| invalid("expected a plain scalar package path"))?;
            let reference = paths.get(&name).ok_or_else(|| invalid("missing named scalar package reference"))?;
            Ok(json!({"package_call": reference, "arguments": arguments.map(|value| expression(value, paths)).collect::<Result<Vec<_>>>()?}))
        }
        _ => Err(invalid("unsupported named scalar expression")),
    }
}

fn integer(literal: &syn::LitInt, negative: bool) -> Result<Value> {
    let tag = match literal.suffix() {
        "" => "i64",
        tag => tag,
    };
    let magnitude = literal.base10_parse::<u64>().map_err(|error| invalid(error.to_string()))?;
    if tag.starts_with('u') && !negative {
        return Ok(json!([tag, magnitude]));
    }
    let value = if negative { -i128::from(magnitude) } else { i128::from(magnitude) };
    let value = i64::try_from(value).map_err(|_| invalid("signed scalar literal out of range"))?;
    Ok(json!([tag, value]))
}

/// Exercise the source reader before the strict wire canonicality check.
/// Each syscall example owns its scalar decisions and their local call edges.
#[test]
#[ignore = "cross-host scalar source normalization"]
fn selected_named_trivia() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples");
    let mut renamed = 0;
    for (name, expected) in [
        ("0004-syscall-echo", 7),
        ("0005-syscall-copy", 10),
        ("0006-syscall-pipe-poll", 7),
        ("0007-syscall-child", 5),
        ("0008-syscall-tcp-echo", 9),
    ] {
        let package = crate::load(
            &root.join(name),
            crate::SUPPORTED_LANGUAGE_VERSIONS,
            crate::LoadOptions::default(),
        ).unwrap();
        assert_eq!(package.tables["functions"].len(), expected, "{name}");
        for (key, row) in &package.tables["functions"] {
            let function = crate::semantic_identity::SemanticFunction::from_row(key, row).unwrap();
            let named = function.named_text.as_ref().unwrap();
            let signature = package.function_signature(row).unwrap();
            let normalize = |source: &str| {
                let block = syn::parse_str::<Block>(source).unwrap();
                let ir = json!(statements(&block, &PackagePaths::new()).unwrap());
                NamedFunctionText::from_ordinary_scalar(&ir, &signature, &function.canonical_body)
                    .unwrap().unwrap()
            };
            let variant = named.text.replacen('{', "{\r\n // input only\r\n\t", 1)
                .replace(';', "; /* trivia */\n");
            assert_ne!(variant, named.text);
            assert_eq!(&normalize(&variant), named, "{key}");
            let mut noncanonical = named.clone();
            noncanonical.text = variant;
            assert!(noncanonical.project_bound(&function.provided_contract_hash, &function.body_hash).is_err());
            if named.text.starts_with("{ let limit = ") {
                let source = named.text.replace("limit", "available");
                let alternate = normalize(&source);
                assert_eq!(alternate.text, source);
                let body = alternate.project_bound(&function.provided_contract_hash, &function.body_hash).unwrap();
                assert_eq!(crate::canonical_ast::encode_body(&body).unwrap(),
                           crate::canonical_ast::encode_body(&function.canonical_body).unwrap());
                let revised = crate::semantic_identity::SemanticFunction::from_projection(
                    &function.function_signature_hash, body, &function.provided_contract_hash,
                    &function.arch, &function.os, Some(alternate),
                ).unwrap();
                assert_eq!(revised.body_hash, function.body_hash);
                assert_ne!(revised.impl_hash, function.impl_hash);
                renamed += 1;
            }
        }
    }
    assert_eq!(renamed, 1);
}

#[test]
fn guarded_direct_receipt_is_exact_even_when_repeated() {
    let pin = "a".repeat(64);
    let required = "b".repeat(64);
    let reference: ScalarReference = serde_json::from_value(json!({
        "kind":"direct",
        "reference":{"impl_hash":pin,"required_contract_hash":required},
        "signature":{"parameters":["u8"],"result":"u8"}
    })).unwrap();
    let call = format!("call(\"{pin}\", \"{required}\", saved)");
    let body = format!("{{ let saved = value; if (saved == 0u8) {{ return {call}; }} return {call}; }}");
    let sig = "(value: U8) -> U8";
    let refs = std::slice::from_ref(&reference);
    let ast = replay(sig, &body, refs).unwrap();
    assert_eq!(references(&ast).unwrap(), refs);
    assert_eq!(replay(sig, &body.replace("saved", "u64"), refs).unwrap(), ast);
    for name in ["None", "r#saved"] {
        assert!(replay(sig, &body.replace("saved", name), refs).is_err());
    }
    assert!(replay(sig, &body, &[]).is_err());
    assert!(replay(sig, &body, &[reference.clone(), reference.clone()]).is_err());
    for field in [&pin, &required] {
        let stale = body.replacen(field, &"c".repeat(64), 1);
        assert!(replay(sig, &stale, refs).is_err());
        let suffix = body.replacen(&format!("{field}\""), &format!("{field}\"suffix"), 1);
        assert!(replay(sig, &suffix, refs).is_err());
    }
    assert!(replay(sig, "{ return value; }", refs).is_err());
}
