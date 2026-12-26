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
    let parameters = args
        .split(", ")
        .map(|arg| {
            let (name, ty) = arg.split_once(": ")?;
            syn::parse_str::<syn::Ident>(name).ok()?;
            Some((name.into(), kind(ty, false)?))
        })
        .collect::<Option<Vec<_>>>()?;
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

fn block(body: &Block, guard: bool) -> Option<Value> {
    let (last, statements) = body.stmts.split_last()?;
    let mut locals = Vec::new();
    for statement in statements {
        locals.push(match statement {
            Stmt::Local(local) if local.attrs.is_empty() => {
                let Pat::Ident(name) = &local.pat else {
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
                json!(["let", name.ident.to_string(), null, expression(&init.expr)?])
            }
            Stmt::Expr(Expr::If(test), _)
                if test.attrs.is_empty() && test.else_branch.is_none() =>
            {
                json!([
                    "guard",
                    expression(&test.cond)?,
                    block(&test.then_branch, true)?
                ])
            }
            _ => return None,
        });
    }
    let tail = match last {
        Stmt::Expr(Expr::Return(r), _) if r.attrs.is_empty() => expression(r.expr.as_ref()?)?,
        Stmt::Expr(expr, None) if !guard => expression(expr)?,
        _ => return None,
    };
    Some(json!([locals, tail]))
}

/// Exact local portable libm roles, including aliases. The second hash is
/// the public requirement, which can differ from the private body contract.
/// A projection pin is never evidence of a binding or a successful proof.
pub fn portable_call(name: &str) -> Option<&'static [String; 2]> {
    use std::{collections::BTreeMap, sync::LazyLock};
    static PINS: LazyLock<BTreeMap<String, [String; 2]>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("portable_float_pins.json"))
            .expect("portable libm operation pins")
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
            json!(["block", block(&b.block, false)?])
        }
        Expr::If(i) if i.attrs.is_empty() => json!([
            "if",
            expression(&i.cond)?,
            ["block", block(&i.then_branch, false)?],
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
                json!(["float", n.suffix().to_uppercase(), n.base10_digits()])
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
                    }) = &*b.right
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
                && p.path.segments.len() == 2
                && p.path
                    .segments
                    .iter()
                    .all(|part| matches!(part.arguments, PathArguments::None))
            {
                let op = p.path.segments[1].ident.to_string();
                if p.path.segments[0].ident == "libm" {
                    if let Some([implementation, required]) = portable_call(&op) {
                        let args = c.args.iter().map(expression).collect::<Option<Vec<_>>>()?;
                        return Some(json!(["direct_call", implementation, required, args, null]));
                    }
                    if c.args.len() != 1 {
                        return None;
                    }
                    let name = format!("libm::{op}");
                    if op != op.to_ascii_lowercase()
                        || (!matches!(op.as_str(), "trunc_f80" | "truncl")
                            && ast::f80_conversion_spelling(&name).is_none()
                            && ast::f80_widening_spelling(&name).is_none())
                    {
                        return None;
                    }
                    // The typed projection consumes only a direct truncation
                    // argument. A standalone truncation is not an AST opcode.
                    return Some(json!(["call", name, [expression(c.args.first()?)?], null]));
                }
                if p.path.segments[0].ident != "f80" {
                    return None;
                }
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

impl NamedFunctionText {
    pub fn is_floating(&self) -> bool {
        self.scalar_signature.as_deref().and_then(surface).is_some()
    }

    pub fn from_floating(
        signature: &FunctionSignature,
        syntax: &Block,
        calls: &FloatCallCatalog,
    ) -> Result<(Self, AstEnvelope)> {
        let prototype = function_signature_text(&signature.typed)?;
        let (params, result) =
            surface(&prototype).ok_or_else(|| invalid("unsupported floating signature"))?;
        let ir =
            block(syntax, false).ok_or_else(|| invalid("unsupported named floating source"))?;
        let body = ast::project_float_ir_with_calls(&params, result, &ir, calls)?;
        let ast = AstEnvelope {
            encoding_version: ast::AST_ENCODING_VERSION,
            body,
        };
        let text = Self {
            version: TEXT_VERSION,
            text: compound::render(syntax)?,
            scalar_signature: Some(prototype),
            scalar_references: super::ordinary_scalar::references(&serde_json::to_value(&ast)?)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        };
        Ok((text, ast))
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
        for entry in &self.scalar_references {
            let ScalarReference::FloatDirect {
                reference,
                signature,
            } = entry
            else {
                return Err(invalid("expected a typed float call"));
            };
            catalog.insert(
                (
                    reference.impl_hash.clone(),
                    reference.required_contract_hash.clone(),
                ),
                signature.clone(),
            );
        }
        let ir = block(&syntax, false).ok_or_else(|| invalid("unsupported floating body"))?;
        let body = ast::project_float_ir_with_calls(&params, result, &ir, &catalog)?;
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
            || self.scalar_references != super::ordinary_scalar::references(&value)?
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
    if function
        .named_text
        .as_ref()
        .is_some_and(NamedFunctionText::is_floating)
    {
        let facts = requirements(&function.canonical_body);
        if (facts.f16c || facts.query)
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
        assert!(!recognizes("(x: Option<I32>, y: F32) -> Option<I32>"));
        for body in [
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
        calls.insert(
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
    fn named_integer_widening_retains_declared_operand_width() {
        for ty in ["I8", "I16", "I32", "I64", "U8", "U16", "U32", "U64"] {
            let tag = ty.to_ascii_lowercase();
            let source = format!("{{ libm::from_{tag}_f80(x) }}");
            let syntax = syn::parse_str(&source).unwrap();
            let project = |kind| {
                NamedFunctionText::from_floating(&sig(kind, "F80"), &syntax, &FloatCallCatalog::new())
            };
            let (text, ast) = project(ty).unwrap();
            let projected = text.project(&"cd".repeat(32)).unwrap();
            assert_eq!(projected, serde_json::to_value(ast).unwrap());
            assert_eq!(projected["body"]["statements"][0]["value"], json!({
                "kind":"f80_from_integer","ty":tag,"operand":{"kind":"binding","id":0}
            }));
            assert!(project(if ty == "U8" { "I8" } else { "U8" }).is_err());
        }
    }

    #[test]
    fn named_float_portable_calls_retain_exact_requirements() {
        let sig = sig("F32", "F32");
        let [id, public] = portable_call("abs_f32").unwrap();
        let mut calls = FloatCallCatalog::new();
        calls.insert((id.clone(), public.clone()), signature(&sig).unwrap());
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
        assert!(text.project(public).is_err());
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
        let mut function =
            SemanticFunction::new(&"ab".repeat(32), value, &"cd".repeat(32), "x86_64", "linux")
                .unwrap();
        function.named_text = Some(text);
        function.validate().unwrap();
        check_scope(&function, "2.5.8.1.1").unwrap();
        assert!(check_scope(&function, "2.5").is_err());
        function.os.clear();
        assert!(check_scope(&function, "2.5.8.1.1").is_err());
    }
}
