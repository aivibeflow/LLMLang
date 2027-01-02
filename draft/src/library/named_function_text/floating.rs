//! Closed ordinary float syntax. Replay derives the AST from printed source
//! and exact typed pins, independently of the server's proof reader.
use super::{compound, NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{
        self as ast, AstEnvelope, BodyType, FloatCallCatalog, FloatCallSignature, GuardedFloat,
    },
    function_signature_text, invalid, FunctionSignature, Result,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
#[cfg(test)]
use std::sync::LazyLock;
use syn::{BinOp, Block, Expr, GenericArgument, Lit, Pat, PathArguments, Stmt, Type, UnOp};

type Surface = (Vec<(String, BodyType)>, BodyType);

fn surface(signature: &str) -> Option<Surface> {
    let (args, result) = signature.strip_prefix('(')?.split_once(") -> ")?;
    let mut float = false;
    let mut kind = |name: &str, output: bool| {
        match name {
            "F16" | "F32" | "F64" | "F80" | "F8E4M3FN" | "F8E5M2" => float = true,
            "Bool" | "U8" | "U16" | "U32" | "U64" | "I8" | "I16" | "I32" | "I64" => (),
            "Option<U8>" | "Option<U16>" | "Option<U32>" | "Option<U64>" | "Option<I8>"
            | "Option<I16>" | "Option<I32>" | "Option<I64>"
                if output =>
            {
                ()
            }
            _ => return None,
        }
        ast::parse_body_type_annotation(name).ok()
    };
    let result = kind(result, true)?;
    let parameters = if args.is_empty() {
        Vec::new()
    } else {
        args.split(", ")
            .map(|arg| {
                let (name, ty) = arg.split_once(": ")?;
                syn::parse_str::<syn::Ident>(name).ok()?;
                Some((name.into(), kind(ty, false)?))
            })
            .collect::<Option<Vec<_>>>()?
    };
    float.then_some((parameters, result))
}

pub fn signature(signature: &FunctionSignature) -> Option<FloatCallSignature> {
    let (parameters, result) = surface(&function_signature_text(&signature.typed).ok()?)?;
    Some(FloatCallSignature {
        parameters: parameters.into_iter().map(|(_, ty)| ty).collect(),
        result,
    })
}

fn literal(expr: &Expr) -> Option<String> {
    let Expr::Lit(syn::ExprLit {
        attrs,
        lit: Lit::Str(s),
    }) = expr
    else {
        return None;
    };
    (attrs.is_empty() && s.suffix().is_empty()).then(|| s.value())
}

fn type_name(ty: &Type) -> Option<String> {
    let Type::Path(path) = ty else { return None };
    path.qself
        .is_none()
        .then_some(path.path.get_ident()?.to_string())
}

// A return exits the function. Treating it as a branch value would
// continue evaluating the expression after an early exit.
enum BlockKind {
    Function,
    Guard,
    Value,
}

fn block(body: &Block, kind: BlockKind) -> Option<Value> {
    let (last, statements) = body.stmts.split_last()?;
    let mut locals = Vec::new();
    for statement in statements {
        locals.push(match statement {
            Stmt::Local(local) if local.attrs.is_empty() => {
                // Keep the annotation in the proof IR. It supplies context for
                // unsuffixed literals, including inside nested blocks.
                let (pattern, annotation) = match &local.pat {
                    Pat::Type(typed) if typed.attrs.is_empty() => {
                        (typed.pat.as_ref(), Some(type_name(&typed.ty)?))
                    }
                    pattern => (pattern, None),
                };
                let Pat::Ident(name) = pattern else {
                    return None;
                };
                let init = local.init.as_ref()?;
                if name.by_ref.is_some()
                    || name.mutability.is_some()
                    || name.subpat.is_some()
                    || !name.attrs.is_empty()
                    || init.diverge.is_some()
                {
                    return None;
                }
                json!([
                    "let",
                    name.ident.to_string(),
                    annotation,
                    expression(&init.expr)?
                ])
            }
            Stmt::Expr(Expr::If(test), _)
                if !matches!(kind, BlockKind::Value)
                    && test.attrs.is_empty()
                    && test.else_branch.is_none() =>
            {
                json!([
                    "guard",
                    expression(&test.cond)?,
                    block(&test.then_branch, BlockKind::Guard)?
                ])
            }
            _ => return None,
        });
    }
    let tail = match last {
        Stmt::Expr(Expr::Return(r), _)
            if !matches!(kind, BlockKind::Value) && r.attrs.is_empty() =>
        {
            expression(r.expr.as_ref()?)?
        }
        Stmt::Expr(expr, None) if !matches!(kind, BlockKind::Guard) => expression(expr)?,
        _ => return None,
    };
    Some(json!([locals, tail]))
}

// Historical examples supply their own bindings. No production resolver
// can select a provider through these test fixtures.
#[cfg(test)]
fn portable_call(name: &str) -> Option<&'static [String; 2]> {
    static PINS: LazyLock<BTreeMap<String, [String; 2]>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("portable_float_pins.json")).unwrap()
    });
    PINS.get(name)
}

#[cfg(test)]
pub(crate) fn conversion_call(name: &str) -> Option<&'static [String; 2]> {
    static PINS: LazyLock<BTreeMap<String, [String; 2]>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("f80_pins.json")).unwrap()
    });
    PINS.get(name)
}

fn expression(expr: &Expr) -> Option<Value> {
    Some(match expr {
        Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none() => {
            json!(["name", p.path.get_ident()?.to_string()])
        }
        Expr::Paren(p) if p.attrs.is_empty() => expression(&p.expr)?,
        Expr::Block(b) if b.attrs.is_empty() && b.label.is_none() => {
            json!(["block", block(&b.block, BlockKind::Value)?])
        }
        Expr::If(i) if i.attrs.is_empty() => json!([
            "if",
            expression(&i.cond)?,
            ["block", block(&i.then_branch, BlockKind::Value)?],
            expression(&i.else_branch.as_ref()?.1)?
        ]),
        Expr::Lit(l) if l.attrs.is_empty() => match &l.lit {
            Lit::Int(n)
                if matches!(
                    n.suffix(),
                    "" | "u8" | "u16" | "u32" | "u64" | "u128" | "i8" | "i16" | "i32" | "i64"
                ) =>
            {
                json!(["integer", n.suffix().to_uppercase(), n.base10_digits()])
            }
            Lit::Float(n) if matches!(n.suffix(), "" | "f32" | "f64" | "f80") => {
                json!(["float", n.suffix().to_uppercase(), crate::float_literal::source_digits(n)?])
            }
            Lit::Bool(b) => json!(["bool", b.value]),
            _ => return None,
        },
        Expr::Unary(u) if u.attrs.is_empty() => {
            let op = match u.op {
                UnOp::Not(_) => "not",
                UnOp::Neg(_) => "negate",
                _ => return None,
            };
            json!([op, expression(&u.expr)?])
        }
        Expr::Cast(c) if c.attrs.is_empty() => {
            let name = type_name(&c.ty)?;
            let operand = expression(&c.expr)?;
            match name.as_str() {
                "i32" => json!(["guarded_float", GuardedFloat::ExactF32ToI32, operand]),
                "i64" => json!(["guarded_float", GuardedFloat::ExactF64ToI64, operand]),
                "F32" | "F64" => json!(["float_cast", name, operand]),
                "I8" | "I16" | "I32" | "I64" | "U8" | "U16" | "U32" | "U64" | "U128" => {
                    json!(["word_cast", name, operand])
                }
                _ => return None,
            }
        }
        Expr::Binary(b) if b.attrs.is_empty() => {
            let left = expression(&b.left)?;
            let right = expression(&b.right)?;
            let op = match b.op {
                BinOp::BitAnd(_) => "&",
                BinOp::BitOr(_) => "|",
                BinOp::BitXor(_) => "^",
                BinOp::Eq(_) => "==",
                BinOp::Ne(_) => "!=",
                BinOp::Lt(_) => "<",
                BinOp::Le(_) => "<=",
                BinOp::Gt(_) => ">",
                BinOp::Ge(_) => ">=",
                BinOp::And(_) => "and",
                BinOp::Or(_) => "or",
                BinOp::Add(_) => "+",
                BinOp::Sub(_) => "-",
                BinOp::Mul(_) => "*",
                BinOp::Div(_) => "/",
                BinOp::Shl(_) | BinOp::Shr(_) => {
                    let direction = matches!(b.op, BinOp::Shl(_));
                    if let Expr::Lit(syn::ExprLit {
                        lit: Lit::Int(count),
                        ..
                    }) = ast::byte_expression_source::unparenthesized(&b.right)
                    {
                        return Some(json!([
                            "word_shift",
                            direction,
                            left,
                            count.base10_parse::<u32>().ok()?
                        ]));
                    }
                    return Some(json!(["dynamic_word_shift", direction, left, right]));
                }
                _ => return None,
            };
            json!(["binary", op, left, right])
        }
        Expr::Call(c) if c.attrs.is_empty() => {
            let Expr::Path(p) = &*c.func else { return None };
            if p.qself.is_none()
                && p.attrs.is_empty()
                && p.path.leading_colon.is_none()
                && p.path.segments.len() >= 2
                && p.path.segments.iter().all(|part| matches!(part.arguments, PathArguments::None))
            {
                if p.path.segments.len() != 2 || p.path.segments[0].ident != "f80" {
                    // Keep the spelling until projection can distinguish the
                    // retained package interface from a local portable call.
                    let name = p.path.segments.iter().map(|s| s.ident.to_string()).collect::<Vec<_>>().join("::");
                    let args = c.args.iter().map(expression).collect::<Option<Vec<_>>>()?;
                    return Some(json!(["call", name, args, null]));
                }
                let op = p.path.segments[1].ident.to_string();
                match (op.as_str(), c.args.len()) {
                    ("from_words", 2) | ("sign_exponent" | "significand", 1) => (),
                    _ => return None,
                }
                return Some(json!([
                    "f80_words",
                    format!("f80::{op}"),
                    c.args.iter().map(expression).collect::<Option<Vec<_>>>()?
                ]));
            }
            if p.qself.is_some()
                || !p.attrs.is_empty()
                || p.path.leading_colon.is_some()
                || p.path.segments.len() != 1
            {
                return None;
            }
            let segment = &p.path.segments[0];
            let mut args = c.args.iter();
            match (
                &segment.arguments,
                segment.ident.to_string().as_str(),
                args.len(),
            ) {
                (PathArguments::None, "Some", 1) => {
                    json!(["some_integer", expression(args.next()?)?])
                }
                (PathArguments::None, "call", 2..) => {
                    let pin = literal(args.next()?)?;
                    let required = literal(args.next()?)?;
                    json!([
                        "direct_call",
                        pin,
                        required,
                        args.map(expression).collect::<Option<Vec<_>>>()?,
                        null
                    ])
                }
                (PathArguments::None, "cpu_supports", 1) if literal(args.next()?)? == "f16c" => {
                    json!(["cpu_supports", "f16c"])
                }
                (PathArguments::None, "asm_xmm_f16c", 2) => json!([
                    "guarded_float",
                    GuardedFloat::template(&literal(args.next()?)?)?,
                    expression(args.next()?)?
                ]),
                (PathArguments::AngleBracketed(types), "bitcast", 1) if types.args.len() == 2 => {
                    let ty = |i: usize| match &types.args[i] {
                        GenericArgument::Type(t) => type_name(t),
                        _ => None,
                    };
                    json!(["bitcast", ty(0)?, ty(1)?, expression(args.next()?)?])
                }
                _ => return None,
            }
        }
        _ => return None,
    })
}

// The wire format has no name column on a direct reference. Keep one
// reference per distinct local path, in first-use order. The remaining
// direct pins and imports retain their canonical sorted order.
fn local_paths(ir: &Value, packages: &ast::FloatPackageCatalog) -> Vec<String> {
    fn visit(node: &Value, seen: &mut BTreeSet<String>, paths: &mut Vec<String>) {
        let Some(items) = node.as_array() else { return };
        if let [tag, name, _, _] = items.as_slice() {
            if tag == "call" {
                if let Some(path) = name.as_str().filter(|s| s.contains("::")) {
                    if seen.insert(path.into()) { paths.push(path.into()); }
                }
            }
        }
        for child in items { visit(child, seen, paths); }
    }
    let mut paths = Vec::new();
    visit(ir, &mut packages.keys().cloned().collect(), &mut paths);
    paths
}

fn references(
    ir: &Value, body: &Value, calls: &FloatCallCatalog, packages: &ast::FloatPackageCatalog,
) -> Result<Vec<ScalarReference>> {
    let mut refs = Vec::new();
    let mut named = BTreeSet::new();
    for path in local_paths(ir, packages) {
        let reference = calls.locals.get(&path).ok_or_else(|| invalid("missing local floating path"))?;
        let key = (reference.impl_hash.clone(), reference.required_contract_hash.clone());
        let signature = calls.signatures.get(&key).ok_or_else(|| invalid("missing floating signature"))?;
        named.insert(key);
        refs.push(ScalarReference::FloatDirect { reference: reference.clone(), signature: signature.clone() });
    }
    refs.extend(super::ordinary_scalar::references(body)?.into_iter().filter(|entry| {
        !matches!(entry, ScalarReference::FloatDirect { reference, .. }
            if named.contains(&(reference.impl_hash.clone(), reference.required_contract_hash.clone())))
    }));
    Ok(refs)
}

fn retained_locals(
    paths: Vec<String>, refs: &[ScalarReference],
) -> Result<BTreeMap<String, ast::DirectCall>> {
    paths.into_iter().enumerate().map(|(index, path)| {
        let Some(ScalarReference::FloatDirect { reference, .. }) = refs.get(index) else {
            return Err(invalid("missing local floating call"));
        };
        Ok((path, reference.clone()))
    }).collect()
}

impl NamedFunctionText {
    pub fn is_floating(&self) -> bool {
        self.scalar_signature.as_deref().and_then(surface).is_some()
    }

    pub fn from_floating(
        signature: &FunctionSignature,
        syntax: &Block,
        calls: &FloatCallCatalog,
    ) -> Result<(Self, AstEnvelope)> {
        Self::from_floating_with_packages(signature, syntax, calls, &ast::FloatPackageCatalog::new())
    }

    pub fn from_floating_with_packages(
        signature: &FunctionSignature,
        syntax: &Block,
        calls: &FloatCallCatalog,
        packages: &ast::FloatPackageCatalog,
    ) -> Result<(Self, AstEnvelope)> {
        let prototype = function_signature_text(&signature.typed)?;
        let (params, result) =
            surface(&prototype).ok_or_else(|| invalid("unsupported floating signature"))?;
        let ir = block(syntax, BlockKind::Function)
            .ok_or_else(|| invalid("unsupported named floating source"))?;
        let body = ast::project_float_ir_with_packages(&params, result, &ir, calls, packages)?;
        let ast = AstEnvelope {
            encoding_version: ast::AST_ENCODING_VERSION,
            body,
        };
        let text = Self {
            version: TEXT_VERSION,
            text: compound::render(syntax)?,
            scalar_signature: Some(prototype),
            scalar_references: references(&ir, &serde_json::to_value(&ast)?, calls, packages)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        Ok((text, ast))
    }

    /// These retained pins describe the source only. An owner must still
    /// independently resolve each path in its selected binding catalog.
    pub fn local_float_calls(&self) -> Result<BTreeMap<String, ast::DirectCall>> {
        let syntax = syn::parse_str::<Block>(&self.text).map_err(|error| invalid(error.to_string()))?;
        let ir = block(&syntax, BlockKind::Function)
            .ok_or_else(|| invalid("unsupported floating body"))?;
        let mut packages = ast::FloatPackageCatalog::new();
        for entry in &self.scalar_references {
            if let ScalarReference::FloatPackage { reference, signature } = entry {
                packages.insert(reference.qualified_interface.replace('.', "::"), (reference.clone(), signature.clone()));
            }
        }
        retained_locals(local_paths(&ir, &packages), &self.scalar_references)
    }

    pub(super) fn floating_body(&self) -> Result<Value> {
        let syntax =
            syn::parse_str::<Block>(&self.text).map_err(|error| invalid(error.to_string()))?;
        let signature = self
            .scalar_signature
            .as_deref()
            .ok_or_else(|| invalid("missing float signature"))?;
        let (params, result) =
            surface(signature).ok_or_else(|| invalid("invalid float signature"))?;
        let mut catalog = FloatCallCatalog::new();
        let mut packages = ast::FloatPackageCatalog::new();
        for entry in &self.scalar_references {
            let duplicate = match entry {
                ScalarReference::FloatDirect { reference, signature } => catalog.signatures.insert(
                    (reference.impl_hash.clone(), reference.required_contract_hash.clone()), signature.clone(),
                ).is_some_and(|old| &old != signature),
                ScalarReference::FloatPackage { reference, signature } => packages.insert(
                    reference.qualified_interface.replace('.', "::"), (reference.clone(), signature.clone()),
                ).is_some(),
                _ => return Err(invalid("unexpected non-floating call reference")),
            };
            if duplicate {
                return Err(invalid("ambiguous floating call reference"));
            }
        }
        let ir = block(&syntax, BlockKind::Function)
            .ok_or_else(|| invalid("unsupported floating body"))?;
        catalog.locals = retained_locals(local_paths(&ir, &packages), &self.scalar_references)?;
        let body = ast::project_float_ir_with_packages(&params, result, &ir, &catalog, &packages)?;
        let value = serde_json::to_value(AstEnvelope {
            encoding_version: ast::AST_ENCODING_VERSION,
            body,
        })?;
        if self.version != TEXT_VERSION
            || self.primitive_reference.is_some()
            || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some()
            || !self.package_references.is_empty()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
            || self.text != compound::render(&syntax)?
            || self.scalar_references != references(&ir, &value, &catalog, &packages)?
        {
            return Err(invalid(
                "noncanonical named floating body or reference list",
            ));
        }
        Ok(value)
    }
}

pub fn recognizes(prototype: &str) -> bool {
    surface(prototype).is_some()
}

/// Derive the required proof and target directly from the typed AST, even
/// on record replay where there is no authored source to consult.
#[derive(Default)]
pub struct Requirements {
    pub guarded: bool,
    pub query: bool,
    pub f16c: bool,
    pub imported: bool,
}

pub fn requirements(body: &Value) -> Requirements {
    fn visit(node: &Value, facts: &mut Requirements) {
        match node {
            Value::Object(fields) => {
                match node["kind"].as_str() {
                    Some("guarded_float") => {
                        facts.guarded = true;
                        facts.f16c |= node["operation"]
                            .as_str()
                            .is_some_and(|op| op.starts_with("f16c_"));
                    }
                    Some("cpu_supports") if node["feature"] == "f16c" => facts.query = true,
                    Some("package_call") if node["signature"].get("floating").is_some() => {
                        facts.imported = true;
                    }
                    _ => {}
                }
                for value in fields.values() {
                    visit(value, facts);
                }
            }
            Value::Array(values) => {
                for value in values {
                    visit(value, facts);
                }
            }
            _ => {}
        }
    }
    let mut facts = Requirements::default();
    visit(body, &mut facts);
    facts
}

pub(crate) fn check_scope(
    function: &crate::semantic_identity::SemanticFunction,
    version: &str,
) -> Result<()> {
    let named = function.named_text.as_ref().is_some_and(NamedFunctionText::is_floating);
    if named || (function.named_text.is_none() && function.canonical_body["body"]["statements"].is_array()) {
        let facts = requirements(&function.canonical_body);
        if facts.imported && (!named || function.arch != "x86_64" || function.os != "linux") {
            return Err(invalid("floating imports require a named Linux x86-64 caller"));
        }
        if named && (facts.f16c || facts.query)
            && (!facts.f16c
                || !facts.query
                || !crate::supports_simd(version)
                || function.arch != "x86_64"
                || function.os != "linux")
        {
            return Err(invalid(
                "F16C requires x86_64 Linux SIMD profile and feature query",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic_identity::{body_hash, SemanticFunction};

    fn sig(from: &str, to: &str) -> FunctionSignature {
        FunctionSignature {
            typed: json!({"parameters":[{"name":"x","type":from}],"result":to}),
        }
    }

    #[test]
    fn named_float_extended_results_require_typed_operands() {
        for (from, to, body) in [
            ("F8E4M3FN", "U8", "{ bitcast::<F8E4M3FN,U8>(x) }"),
            ("F8E5M2", "U8", "{ bitcast::<F8E5M2,U8>(x) }"),
            ("F64", "U64", "{ bitcast::<F64, U64>(x) >> ((1)) }"),
            ("F80", "U16", "{ f80::sign_exponent(x) }"),
            ("F80", "Option<U64>", "{ Some(f80::significand(x)) }"),
        ] {
            let (text, ast) = NamedFunctionText::from_floating(
                &sig(from, to),
                &syn::parse_str(body).unwrap(),
                &FloatCallCatalog::new(),
            )
            .unwrap();
            assert_eq!(
                text.project(&"cd".repeat(32)).unwrap(),
                serde_json::to_value(ast).unwrap()
            );
        }
        assert!(recognizes("() -> F64"));
        assert!(!recognizes("() -> I32"));
        assert!(!recognizes("(x: Option<I32>, y: F32) -> Option<I32>"));
        for body in [
            "{ (bitcast::<F32, U32>(x) >> (32u8)) as U64 }",
            "{ f80::significand(x) }",
            "{ f80::unknown(x) }",
            "{ f80::sign_exponent(x,x) }",
        ] {
            assert!(NamedFunctionText::from_floating(
                &sig("F32", "U64"),
                &syn::parse_str(body).unwrap(),
                &FloatCallCatalog::new()
            )
            .is_err());
        }
    }

    #[test]
    fn named_float_round_trip_and_pin_integrity() {
        let signature = sig("F32", "F32");
        let pin = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let mut calls = FloatCallCatalog::new();
        calls.signatures.insert(
            (pin.clone(), contract.clone()),
            super::signature(&signature).unwrap(),
        );
        let syntax = syn::parse_str(&format!("{{call(\"{pin}\",\"{contract}\",x)}}")).unwrap();
        let (mut text, ast) =
            NamedFunctionText::from_floating(&signature, &syntax, &calls).unwrap();
        let envelope = serde_json::to_value(ast).unwrap();
        assert_eq!(text.project(&contract).unwrap(), envelope);
        assert!(text.check_signature(&sig("F64", "F64")).is_err());
        assert!(
            NamedFunctionText::from_floating(&signature, &syntax, &FloatCallCatalog::new())
                .is_err()
        );
        let old = text.text.clone();
        text.text.push(' ');
        assert!(text.project(&contract).is_err());
        text.text = old.replace(&pin, &contract);
        assert!(text.project(&contract).is_err());
        text.text = old;
        text.scalar_references.clear();
        assert!(text.project(&contract).is_err());
    }

    #[test]
    fn named_integer_conversions_replay_only_with_exact_pins() {
        for ty in ["I8", "I16", "I32", "I64", "U8", "U16", "U32", "U64"] {
            let name = format!("from_{}_f80", ty.to_ascii_lowercase());
            let [id, required] = conversion_call(&name).unwrap();
            let mut calls = FloatCallCatalog::new();
            calls.signatures.insert(
                (id.clone(), required.clone()),
                signature(&sig(ty, "F80")).unwrap(),
            );
            calls.locals.insert(format!("libm::{name}"), ast::DirectCall {
                impl_hash: id.clone(), required_contract_hash: required.clone(),
            });
            let project = |kind, source: &str| {
                NamedFunctionText::from_floating(
                    &sig(kind, "F80"),
                    &syn::parse_str(source).unwrap(),
                    &calls,
                )
            };
            let source = format!("{{ libm::{name}(x) }}");
            let (mut text, ast) = project(ty, &source).unwrap();
            let exact = format!(r#"{{ call("{id}","{required}",x) }}"#);
            assert_eq!(project(ty, &exact).unwrap().1, ast);
            assert_eq!(
                text.project(required).unwrap(),
                serde_json::to_value(ast).unwrap()
            );
            assert_eq!(text.scalar_references.len(), 1);
            text.scalar_references.clear();
            assert!(text.project(required).is_err());
            assert!(project(if ty == "U8" { "I8" } else { "U8" }, &source).is_err());
        }

        let [id, required] = conversion_call("try_to_i8_f80").unwrap();
        let [trunc, rule] = conversion_call("trunc_f80").unwrap();
        let checked = sig("F80", "Option<I8>");
        let mut calls = FloatCallCatalog::new();
        calls.integral.insert((id.clone(), required.clone()));
        for (name, pin, contract) in [
            ("try_to_i8_f80", id, required), ("trunc_f80", trunc, rule), ("truncl", trunc, rule),
        ] {
            calls.locals.insert(format!("libm::{name}"), ast::DirectCall {
                impl_hash: pin.clone(), required_contract_hash: contract.clone(),
            });
        }
        calls.signatures = BTreeMap::from([
            ((id.clone(), required.clone()), signature(&checked).unwrap()),
            (
                (trunc.clone(), rule.clone()),
                signature(&sig("F80", "F80")).unwrap(),
            ),
        ]);
        let project = |s: &str| {
            NamedFunctionText::from_floating(&checked, &syn::parse_str(s).unwrap(), &calls)
        };
        let (text, ast) = project("{ libm::try_to_i8_f80(libm::truncl(x)) }").unwrap();
        let direct = format!(r#"{{ call("{id}","{required}",libm::trunc_f80(x)) }}"#);
        assert_eq!(project(&direct).unwrap().1, ast);
        assert_eq!(
            text.project(required).unwrap(),
            serde_json::to_value(ast).unwrap()
        );
        assert_eq!(text.scalar_references.len(), 2);
        for index in 0..2 {
            let mut changed = text.clone();
            let ScalarReference::FloatDirect { signature, .. } =
                &mut changed.scalar_references[index]
            else {
                panic!("missing exact float call")
            };
            signature.parameters.clear();
            assert!(changed.project(required).is_err());
            changed.scalar_references.remove(index);
            assert!(changed.project(required).is_err());
        }
    }

    #[test]
    fn named_float_portable_calls_retain_exact_requirements() {
        let sig = sig("F32", "F32");
        let [id, public] = portable_call("abs_f32").unwrap();
        let mut calls = FloatCallCatalog::new();
        calls.signatures.insert((id.clone(), public.clone()), signature(&sig).unwrap());
        for name in ["abs_f32", "fabsf"] {
            calls.locals.insert(format!("libm::{name}"), ast::DirectCall {
                impl_hash: id.clone(), required_contract_hash: public.clone(),
            });
        }
        let project = |src: &str| {
            NamedFunctionText::from_floating(&sig, &syn::parse_str(src).unwrap(), &calls)
        };
        let (mut text, ast) = project("{ libm::abs_f32(x) }").unwrap();
        assert_eq!(
            text.project(public).unwrap(),
            serde_json::to_value(&ast).unwrap()
        );
        assert_eq!(project("{ libm::fabsf(x) }").unwrap().1, ast);
        for bad in [
            "{ libm::abs_f32(x,x) }",
            "{ libm::ABS_F32(x) }",
            "{ libm::abs_f64(x) }",
            "{ libm::sqrt_f32(x) }",
            "{ other::abs_f32(x) }",
        ] {
            assert!(project(bad).is_err(), "{bad}");
        }
        let ScalarReference::FloatDirect { reference, .. } = &mut text.scalar_references[0] else {
            panic!("missing exact float reference");
        };
        assert_eq!(&reference.impl_hash, id);
        assert_eq!(&reference.required_contract_hash, public);
        reference.required_contract_hash = "ab".repeat(32);
        // Standalone replay reconstructs the supplied reference. Owner
        // validation rejects a changed pin even if the signature matches.
        assert_ne!(text.project(public).unwrap(), serde_json::to_value(&ast).unwrap());
    }

    #[test]
    fn named_float_local_types_supply_context_without_erasing_scope() {
        let project = |source: &str| {
            NamedFunctionText::from_floating(
                &sig("F16", "F32"),
                &syn::parse_str(source).unwrap(),
                &FloatCallCatalog::new(),
            )
        };
        let (text, ast) = project(
            r#"{ let ready: Bool = cpu_supports("f16c");
                 if ready { let y: F32 = asm_xmm_f16c("vcvtph2ps", x); y }
                 else { let zero: F32 = 0.0; zero } }"#,
        )
        .unwrap();
        let value = serde_json::to_value(&ast).unwrap();
        let facts = requirements(&value);
        assert!(facts.guarded && facts.query && facts.f16c);
        assert_eq!(text.project(&"cd".repeat(32)).unwrap(), value);
        assert_eq!(project(&text.text).unwrap(), (text, ast));

        for source in [
            "{ let y = if true { return 1.0f32; } else { 0.0f32 }; y + 1.0f32 }",
            "{ let y = if true { if true { return 1.0f32; } 0.0f32 } else { 0.0f32 }; y + 1.0f32 }",
            "{ let y = 0.0; y }",
            "{ let y: F32 = 0.0f64; y }",
            "{ let y: F32 = x; y }",
            "{ let mut y: F32 = 0.0; y }",
            "{ let y: other::F32 = 0.0; y }",
            "{ let y: F32<U8> = 0.0; y }",
            "{ let _: F32 = 0.0; 1.0 }",
        ] {
            assert!(project(source).is_err(), "{source}");
        }
    }

    #[test]
    fn named_float_guard_identity_and_scope() {
        let project = |condition: &str| {
            let syntax=syn::parse_str(&format!(r#"{{ if {condition}cpu_supports("f16c") {{ asm_xmm_f16c("vcvtph2ps", x) }} else {{ 0.0f32 }} }}"#)).unwrap();
            NamedFunctionText::from_floating(&sig("F16", "F32"), &syntax, &FloatCallCatalog::new())
                .unwrap()
        };
        let (text, ast) = project("");
        let value = serde_json::to_value(ast).unwrap();
        let facts = requirements(&value);
        assert!(facts.query && facts.f16c && facts.guarded);
        assert_ne!(
            body_hash(&value).unwrap(),
            body_hash(&serde_json::to_value(project("!").1).unwrap()).unwrap()
        );
        let mut function = SemanticFunction::from_projection(
            &"ab".repeat(32), value, &"cd".repeat(32), "x86_64", "linux", Some(text),
        )
        .unwrap();
        function.validate().unwrap();
        check_scope(&function, "2.5.8.1.1").unwrap();
        assert!(check_scope(&function, "2.5").is_err());
        function.os.clear();
        assert!(check_scope(&function, "2.5.8.1.1").is_err());
    }
}
