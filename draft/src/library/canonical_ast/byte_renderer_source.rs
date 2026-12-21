//! Reconstruct typed frame renderer bodies from named source.
//! The source reader neither selects native providers nor grants publication.

use super::{
    byte_expression_source as bx, byte_vector_source, renderer_header, shared_byte_match,
    AstEnvelope, AuthoredExpression as E, AuthoredMatchArm, AuthoredPattern, AuthoredPlace,
    AuthoredStatement as S, BodyType, ByteRange, CheckedArithmetic, PackageCall,
    PackageCallSignature, ScalarBody, ScalarType, AST_ENCODING_VERSION,
};
use crate::{invalid, Error, FunctionSignature, Result};
use quote::ToTokens;
use std::collections::{BTreeMap, BTreeSet};
use syn::{BinOp, Block, Expr, ExprIf, ExprPath, Lit, Pat, Stmt};

pub const SIGNATURE: &str = "(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec";
pub mod reserved;

#[derive(Clone, Copy)]
pub enum SizeSpelling {
    Legacy,
    Active,
}

/// Reconstruct the ordinary counted renderer fragment under exactly the
/// given clone and append requirements. Names, operands and statements all
/// come from the parsed text. Verification must separately establish bounds,
/// selected-provider behavior and source-to-emission correspondence.
pub fn project(
    signature: &FunctionSignature,
    syntax: &Block,
    [clone, append]: &[PackageCall; 2],
    spelling: SizeSpelling,
) -> Result<AstEnvelope> {
    if crate::function_signature_text(&signature.typed)? != SIGNATURE
        || signature.callable_kind() != crate::CallableKind::Synchronous
        || signature.typed.get("safety").is_some()
        || signature.typed.get("type_parameters").is_some()
        || clone.qualified_interface != "stdlib.to_vec"
        || append.qualified_interface != "stdlib.extend_from_slice"
    {
        return Err(invalid(
            "expected the exact frame renderer signature and vector requirements",
        ));
    }
    PackageCallSignature::byte_vector(clone)?;
    PackageCallSignature::byte_vector(append)?;
    let (parameters, result, statements) = read(syntax, clone, append, spelling)?;
    Ok(AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: ScalarBody::normalize(&parameters, result, &statements)?,
    })
}

type RendererSource = ([(String, BodyType); 3], BodyType, Vec<S>);

fn read(syntax: &Block, clone: &PackageCall, append: &PackageCall, spelling: SizeSpelling) -> Result<RendererSource> {
    let parameters = [
        (
            "input".into(),
            super::parse_body_type_annotation("ByteSlice")?,
        ),
        ("helper".into(), BodyType::Scalar(ScalarType::Bool)),
        ("callee_arity".into(), BodyType::Scalar(ScalarType::U8)),
    ];
    let result = super::parse_body_type_annotation("ByteVec")?;
    let requirements = [clone, append]
        .into_iter()
        .map(|reference| (reference.qualified_interface.clone(), reference.clone()))
        .collect();
    let mut reader = Lower {
        slots: vec![parameters
            .iter()
            .map(|(name, ty): &(String, BodyType)| (name.clone(), (ty.clone(), false)))
            .collect()],
        result: result.clone(),
        requirements,
        used_requirements: BTreeSet::new(),
        size: match spelling {
            SizeSpelling::Legacy => "Usize",
            SizeSpelling::Active => "USize",
        },
    };
    let statements = reader.statements(&syntax.stmts, true)?;
    if reader.used_requirements.len() != reader.requirements.len() {
        return Err(invalid(
            "renderer text does not use both vector requirements",
        ));
    }
    Ok((parameters, result, statements))
}

fn expression_error(error: bx::ProjectionError<Error>) -> Error {
    match error {
        bx::ProjectionError::Source { error, .. } | bx::ProjectionError::Operand(error) => error,
    }
}

fn vector_error(error: byte_vector_source::ProjectionError<Error>) -> Error {
    match error {
        byte_vector_source::ProjectionError::Model(error)
        | byte_vector_source::ProjectionError::Context(error) => error,
        byte_vector_source::ProjectionError::Source { message, .. } => invalid(message),
    }
}

fn match_error(error: shared_byte_match::ProjectionError<Error>) -> Error {
    match error {
        shared_byte_match::ProjectionError::Shape => {
            invalid("expected ordered byte patterns with static views")
        }
        shared_byte_match::ProjectionError::LiteralPattern(_) => {
            invalid("expected a byte literal in a static byte view match")
        }
        shared_byte_match::ProjectionError::Context(error) => error,
    }
}

fn header_error(error: renderer_header::ProjectionError<Error>) -> Error {
    match error {
        renderer_header::ProjectionError::Shape => {
            invalid("expected an ordered renderer header choice with static byte branches")
        }
        renderer_header::ProjectionError::Expression(error) => error,
    }
}

fn compound(operator: &BinOp) -> Option<CheckedArithmetic> {
    match operator {
        BinOp::AddAssign(_) => Some(CheckedArithmetic::Add),
        BinOp::SubAssign(_) => Some(CheckedArithmetic::Subtract),
        BinOp::MulAssign(_) => Some(CheckedArithmetic::Multiply),
        BinOp::DivAssign(_) => Some(CheckedArithmetic::Divide),
        _ => None,
    }
}

fn qualified_call(call: &syn::ExprCall) -> Result<String> {
    let Expr::Path(callee) = call.func.as_ref() else {
        return Err(invalid("expected a qualified call"));
    };
    if callee.path.leading_colon.is_some()
        || callee.qself.is_some()
        || !callee.attrs.is_empty()
        || !call.attrs.is_empty()
        || callee.path.segments.len() != 2
        || callee
            .path
            .segments
            .iter()
            .any(|segment| !segment.arguments.is_empty())
    {
        return Err(invalid("invalid qualified call"));
    }
    Ok(format!(
        "{}.{}",
        callee.path.segments[0].ident, callee.path.segments[1].ident
    ))
}

fn is_vector_clone(expression: &Expr) -> bool {
    matches!(bx::unparenthesized(expression), Expr::Call(call)
        if qualified_call(call).is_ok_and(|name| name == "stdlib.to_vec"))
}

fn byte_range(pattern: &Pat) -> Result<ByteRange> {
    let literal = |value: &Expr| match value {
        Expr::Lit(syn::ExprLit {
            attrs,
            lit: Lit::Byte(byte),
        }) if attrs.is_empty() => Ok(byte.value()),
        _ => Err(invalid("expected a byte literal")),
    };
    match pattern {
        Pat::Lit(value) if value.attrs.is_empty() => {
            let Lit::Byte(byte) = &value.lit else {
                return Err(invalid("expected a byte literal"));
            };
            Ok(ByteRange {
                start: byte.value(),
                end: byte.value(),
            })
        }
        Pat::Range(range)
            if range.attrs.is_empty() && matches!(range.limits, syn::RangeLimits::Closed(_)) =>
        {
            let (Some(start), Some(end)) = (&range.start, &range.end) else {
                return Err(invalid("byte intervals require both endpoints"));
            };
            let (start, end) = (literal(start)?, literal(end)?);
            if start > end {
                return Err(invalid("byte interval endpoints are reversed"));
            }
            Ok(ByteRange { start, end })
        }
        _ => Err(invalid(
            "expected a byte literal or inclusive byte interval",
        )),
    }
}

fn name(expr: &ExprPath) -> Result<String> {
    let Some(ident) = expr.path.get_ident() else {
        return Err(invalid("nonlocal binding"));
    };
    if expr.qself.is_some() || !expr.attrs.is_empty() || ident.to_string().starts_with("r#") {
        return Err(invalid("nonlocal binding"));
    }
    Ok(ident.to_string())
}

struct Lower {
    slots: Vec<BTreeMap<String, (BodyType, bool)>>,
    result: BodyType,
    requirements: BTreeMap<String, PackageCall>,
    used_requirements: BTreeSet<String>,
    size: &'static str,
}

impl Lower {
    fn slot(&self, name: &str) -> Option<(&BodyType, bool)> {
        self.slots
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .map(|(ty, mutable)| (ty, *mutable))
    }
    fn expression(&mut self, expr: &Expr) -> Result<bx::Typed> {
        let expr = bx::unparenthesized(expr);
        let size = self.size;
        if let Some(typed) =
            bx::project(expr, size, |operand| self.expression(operand)).map_err(expression_error)?
        {
            return Ok(typed);
        }
        match expr {
            Expr::Path(path) => {
                let name = name(path)?;
                let ty = self
                    .slot(&name)
                    .ok_or_else(|| invalid(format!("missing {name}")))?
                    .0
                    .clone();
                Ok((E::Name(name), ty))
            }
            Expr::Call(call) => {
                let qualified = qualified_call(call)?;
                let reference = self
                    .requirements
                    .get(&qualified)
                    .cloned()
                    .ok_or_else(|| invalid(format!("missing requirement {qualified}")))?;
                let projected = byte_vector_source::project(
                    call,
                    &reference,
                    true,
                    bx::unparenthesized,
                    bx::shared_byte_string,
                    self,
                )
                .map_err(vector_error)?;
                self.used_requirements.insert(qualified);
                Ok(projected)
            }
            Expr::If(choice) => self.choice(choice),
            Expr::Match(branch) => shared_byte_match::project(
                branch,
                bx::unparenthesized,
                bx::complete_static_bytes,
                self,
            )
            .map_err(match_error)?
            .ok_or_else(|| invalid("unsupported value match")),
            _ => Err(invalid("unsupported expression in frame renderer")),
        }
    }
    fn choice(&mut self, choice: &ExprIf) -> Result<bx::Typed> {
        if let Some(header) = renderer_header::project(
            choice,
            bx::unparenthesized,
            bx::complete_static_bytes,
            |operand| self.expression(operand),
        )
        .map_err(header_error)?
        {
            return Ok(header);
        }
        let Some((_, otherwise)) = &choice.else_branch else {
            return Err(invalid("missing value alternative"));
        };
        let Expr::Block(otherwise) = bx::unparenthesized(otherwise) else {
            return Err(invalid("expected alternative block"));
        };
        let ([Stmt::Expr(yes, None)], [Stmt::Expr(no, None)]) = (
            choice.then_branch.stmts.as_slice(),
            otherwise.block.stmts.as_slice(),
        ) else {
            return Err(invalid("expected value branches"));
        };
        if !choice.attrs.is_empty() || !otherwise.attrs.is_empty() || otherwise.label.is_some() {
            return Err(invalid("invalid value branches"));
        }
        let (condition, cond_type) = self.expression(&choice.cond)?;
        let (then_value, ty) = self.expression(yes)?;
        let (else_value, else_ty) = self.expression(no)?;
        let byte_view = super::parse_body_type_annotation("ByteSlice")?;
        if cond_type != BodyType::Scalar(ScalarType::Bool)
            || ty != else_ty
            || ![BodyType::Scalar(ScalarType::Usize), byte_view].contains(&ty)
        {
            return Err(invalid("inconsistent value branch"));
        }
        Ok((
            E::ValueIf {
                ty: ty.clone(),
                condition: Box::new(condition),
                then_statements: vec![],
                then_value: Box::new(then_value),
                else_statements: vec![],
                else_value: Box::new(else_value),
            },
            ty,
        ))
    }
    fn nested(&mut self, body: &[Stmt], tail: bool) -> Result<Vec<S>> {
        self.slots.push(BTreeMap::new());
        let lowered = self.statements(body, tail);
        self.slots.pop();
        lowered
    }
    fn statements(&mut self, body: &[Stmt], tail: bool) -> Result<Vec<S>> {
        let mut out = vec![];
        for (position, stmt) in body.iter().enumerate() {
            let is_tail = tail && position + 1 == body.len();
            match stmt {
                Stmt::Local(local) => {
                    let Some(init) = &local.init else {
                        return Err(invalid("missing initializer"));
                    };
                    let (pat, annotation) = match &local.pat {
                        Pat::Type(ty) if ty.attrs.is_empty() => {
                            (ty.pat.as_ref(), Some(ty.ty.as_ref()))
                        }
                        Pat::Type(_) => return Err(invalid("attributed local type")),
                        pat => (pat, None),
                    };
                    let Pat::Ident(binding) = pat else {
                        return Err(invalid("nonlocal pattern"));
                    };
                    if !local.attrs.is_empty()
                        || !binding.attrs.is_empty()
                        || binding.by_ref.is_some()
                        || binding.subpat.is_some()
                        || binding.ident.to_string().starts_with("r#")
                        || init.diverge.is_some()
                    {
                        return Err(invalid("invalid local declaration"));
                    }
                    let typed = if let Expr::Lit(syn::ExprLit {
                        attrs,
                        lit: Lit::ByteStr(bytes),
                    }) = bx::unparenthesized(&init.expr)
                    {
                        if !attrs.is_empty()
                            || !bytes.suffix().is_empty()
                            || binding.mutability.is_some()
                        {
                            return Err(invalid("invalid byte binding"));
                        }
                        (
                            E::ByteString(bytes.value()),
                            super::parse_body_type_annotation("ByteSlice")?,
                        )
                    } else {
                        self.expression(&init.expr)?
                    };
                    let (initializer, ty) = if let Some(annotation) = annotation {
                        let spelled = annotation.to_token_stream().to_string();
                        let declared = match spelled.as_str() {
                            "Vec < u8 >" if is_vector_clone(&init.expr) => "Vector<U8>",
                            "USize" | "Usize" if spelled == self.size => "Usize",
                            "USize" | "Usize" => {
                                return Err(invalid(
                                    "index annotation uses a different source profile",
                                ))
                            }
                            other => other,
                        };
                        let declared = super::parse_body_type_annotation(declared)?;
                        let (value, ty) = bx::adapt_integer_literal(typed, &declared);
                        if ty != declared {
                            return Err(invalid("mismatched declaration"));
                        }
                        (value, ty)
                    } else {
                        typed
                    };
                    let name = binding.ident.to_string();
                    self.slots
                        .last_mut()
                        .unwrap()
                        .insert(name.clone(), (ty.clone(), binding.mutability.is_some()));
                    out.push(S::Let {
                        name,
                        ty,
                        initializer,
                    });
                }
                Stmt::Expr(expr, semicolon) => match bx::unparenthesized(expr) {
                    Expr::Return(ret) if ret.attrs.is_empty() => {
                        let result = ret
                            .expr
                            .as_deref()
                            .ok_or_else(|| invalid("missing return value"))?;
                        let (value, ty) = self.expression(result)?;
                        if ty != self.result {
                            return Err(invalid("mismatched return"));
                        }
                        out.push(S::Return(value));
                    }
                    Expr::If(branch) => out.push(self.if_statement(branch)?),
                    Expr::While(loop_) if loop_.attrs.is_empty() && loop_.label.is_none() => {
                        let condition = self.condition(&loop_.cond)?;
                        out.push(S::While {
                            condition,
                            body: self.nested(&loop_.body.stmts, false)?,
                        });
                    }
                    Expr::Match(branch) => {
                        let tail=is_tail&&semicolon.is_none()&&!branch.arms.iter().any(|arm|matches!(arm.body.as_ref(),Expr::Tuple(tuple) if tuple.elems.is_empty()&&tuple.attrs.is_empty()));
                        let (scrutinee, ty) = self.expression(&branch.expr)?;
                        if ty != BodyType::Scalar(ScalarType::U8) || !branch.attrs.is_empty() {
                            return Err(invalid("invalid byte statement match"));
                        }
                        let mut arms = vec![];
                        for arm in &branch.arms {
                            if !arm.attrs.is_empty() || arm.guard.is_some() {
                                return Err(invalid("guarded statement arm"));
                            }
                            let pattern = match &arm.pat {
                                Pat::Wild(wild) if wild.attrs.is_empty() => {
                                    AuthoredPattern::Wildcard
                                }
                                Pat::Or(pattern) if pattern.attrs.is_empty() => {
                                    AuthoredPattern::ByteRanges(
                                        pattern
                                            .cases
                                            .iter()
                                            .map(byte_range)
                                            .collect::<Result<_>>()?,
                                    )
                                }
                                literal => AuthoredPattern::ByteRanges(vec![byte_range(literal)?]),
                            };
                            let statements = match arm.body.as_ref() {
                                Expr::Tuple(tuple)
                                    if tuple.elems.is_empty()
                                        && tuple.attrs.is_empty()
                                        && !tail =>
                                {
                                    vec![]
                                }
                                Expr::Block(block)
                                    if block.attrs.is_empty() && block.label.is_none() =>
                                {
                                    self.nested(&block.block.stmts, tail)?
                                }
                                body => self.nested(&[Stmt::Expr(body.clone(), None)], tail)?,
                            };
                            arms.push(AuthoredMatchArm {
                                pattern,
                                guard: None,
                                statements,
                            });
                        }
                        out.push(S::Match { scrutinee, arms });
                    }
                    Expr::Assign(assign) if assign.attrs.is_empty() => {
                        out.push(self.assign(&assign.left, &assign.right, None)?)
                    }
                    Expr::Binary(update)
                        if update.attrs.is_empty() && compound(&update.op).is_some() =>
                    {
                        out.push(self.assign(&update.left, &update.right, compound(&update.op))?)
                    }
                    value if is_tail && semicolon.is_none() => {
                        let (value, ty) = self.expression(value)?;
                        if ty != self.result {
                            return Err(invalid("mismatched implicit return"));
                        }
                        out.push(S::Return(value));
                    }
                    Expr::Call(_) => {
                        let (mut value, _) = self.expression(expr)?;
                        out.extend(byte_vector_source::materialize_discarded_fragment(
                            &mut value, position,
                        ));
                        out.push(S::Discard(value));
                    }
                    _ => return Err(invalid("unsupported statement in frame renderer")),
                },
                _ => return Err(invalid("unknown statement")),
            }
        }
        Ok(out)
    }
    fn assign(
        &mut self,
        left: &Expr,
        right: &Expr,
        compound: Option<CheckedArithmetic>,
    ) -> Result<S> {
        let Expr::Path(path) = bx::unparenthesized(left) else {
            return Err(invalid("nonlocal assignment"));
        };
        let name = name(path)?;
        let (place, mutable) = self
            .slot(&name)
            .ok_or_else(|| invalid("unbound assignment"))?;
        if !mutable {
            return Err(invalid("immutable assignment"));
        }
        let place = place.clone();
        let (value, ty) = bx::adapt_integer_literal(self.expression(right)?, &place);
        if ty != place {
            return Err(invalid("mismatched assignment"));
        }
        Ok(S::Assign {
            place: AuthoredPlace::Local(name),
            compound,
            value,
        })
    }
    fn condition(&mut self, source: &Expr) -> Result<E> {
        let (condition, ty) = self.expression(source)?;
        if ty != BodyType::Scalar(ScalarType::Bool) {
            return Err(invalid("a statement condition requires Bool"));
        }
        Ok(condition)
    }
    fn if_statement(&mut self, branch: &ExprIf) -> Result<S> {
        if !branch.attrs.is_empty() {
            return Err(invalid("invalid if"));
        }
        let condition = self.condition(&branch.cond)?;
        let then_branch = self.nested(&branch.then_branch.stmts, true)?;
        let else_branch = match &branch.else_branch {
            None => vec![],
            Some((_, branch)) => match bx::unparenthesized(branch) {
                Expr::Block(block) if block.attrs.is_empty() && block.label.is_none() => {
                    self.nested(&block.block.stmts, true)?
                }
                Expr::If(branch) => vec![self.if_statement(branch)?],
                _ => return Err(invalid("invalid else")),
            },
        };
        Ok(S::If {
            condition,
            then_branch,
            else_branch,
        })
    }
}
impl shared_byte_match::Context for Lower {
    type Error = Error;
    fn binding_name(&self, path: &ExprPath) -> Result<String> {
        name(path)
    }
    fn is_immutable_byte(&self, value: &str) -> bool {
        self.slot(value)
            .is_some_and(|(ty, mutable)| !mutable && *ty == BodyType::Scalar(ScalarType::U8))
    }
    fn expression(&mut self, value: &Expr) -> Result<bx::Typed> {
        self.expression(value)
    }
    fn result_type(&self) -> &BodyType {
        &self.result
    }
}
impl byte_vector_source::Context for Lower {
    type Error = Error;
    fn binding_name(&self, path: &ExprPath) -> Result<String> {
        name(path)
    }
    fn binding(&self, value: &str) -> Option<(&BodyType, bool)> {
        self.slot(value)
    }
    fn expression(&mut self, value: &Expr) -> Result<bx::Typed> {
        self.expression(value)
    }
    fn byte_array(&mut self, value: &syn::ExprArray) -> Result<E> {
        bx::array(value, Some(&BodyType::Scalar(ScalarType::U8)), |operand| {
            self.expression(operand)
        })
        .map(|(e, _)| e)
        .map_err(expression_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r#"{
        let length = slice::len(input);
        if length < 9 || length > 1284 { return stdlib::to_vec(b""); }
        let count: USize = (length - 4) / 5;
        if 4 + count * 5 != length { return stdlib::to_vec(b""); }
        let hex = b"0123456789abcdef";
        let reads = input[2] == b'R';
        let header = if reads { &b"read"[..] } else {
            match (helper, input[3]) {
                (true, 0) => &b"helper zero"[..],
                (true, 1) => &b"helper one"[..],
                (true, _) => &b"helper many"[..],
                (false, 0) => &b"scalar zero"[..],
                (false, 1) => &b"scalar one"[..],
                (false, _) => &b"scalar many"[..],
            }
        };
        let mut output: Vec<u8> = stdlib::to_vec(header);
        let mut index: USize = 0;
        while index < count {
            let offset: USize = 4 + index * 5;
            let opcode = input[offset];
            let format = match opcode {
                b'a' if reads && callee_arity == 255 => &b"array"[..],
                _ => &b"other"[..],
            };
            match opcode {
                b'a' | b'A' => {
                    let first = input[offset + 1];
                    let digits = [b'v', hex[(first / 16) as USize], hex[(first - (first / 16) * 16) as USize]];
                    stdlib::extend_from_slice(output, &digits);
                }
                _ => { stdlib::extend_from_slice(output, format); }
            }
            index += 1;
        }
        output
    }"#;

    fn reference(name: &str, signature: &str, contract: &str) -> PackageCall {
        PackageCall {
            package_slot: "stdlib".into(),
            qualified_interface: name.into(),
            required_interface_hash: crate::semantic_identity::interface_hash(
                name, contract, signature,
            )
            .unwrap(),
            required_contract_hash: contract.into(),
            function_signature_hash: signature.into(),
        }
    }

    fn requirements() -> [PackageCall; 2] {
        [
            reference(
                "stdlib.to_vec",
                "e4cba34dc9aac60b92da6b8798ad5d8a28b66dd19335857acf4d2ed1a7d1147f",
                "77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f",
            ),
            reference(
                "stdlib.extend_from_slice",
                "1c868a1b9c782b1736a53640039707febbb1019c304390a71cac47c544fe0fb0",
                "c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c",
            ),
        ]
    }

    fn signature() -> FunctionSignature {
        crate::parse_function_signature(
            &crate::Manifest {
                language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
                language_component_registry_digest: crate::language_component_registry_digest(),
                dependencies: Default::default(),
            },
            SIGNATURE,
        )
        .unwrap()
    }

    #[test]
    fn renderer_wire_identity_replays_without_package_admission() -> Result<()> {
        use crate::named_function_text::NamedFunctionText;
        use crate::semantic_identity::SemanticFunction;
        let signature = signature();
        let (named, body) =
            NamedFunctionText::from_counted_renderer(SOURCE, &signature, requirements())?;
        let mut package = crate::Package::empty(crate::canonical_ast::file_acquisition::manifest())
            .as_unified_profile()?;
        let signature_hash = package.stage_function_signature(&signature.typed)?;
        let mut function = SemanticFunction::new(
            &signature_hash,
            serde_json::to_value(body)?,
            super::super::BOOTSTRAP_LENGTH_CONTRACT,
            "x86_64",
            "linux",
        )?;
        function.named_text = Some(named);
        let saved = function.to_row()?;
        // Reconstruct the record through the internal wire codec before exercising admission.
        let bytes = crate::record::encode_unified_function_row(&function.impl_hash, &saved)?;
        let (key, row) = crate::record::decode_unified_function_row(&bytes)?;
        assert_eq!(key, function.impl_hash);
        assert_eq!(row, saved);
        assert_eq!(
            crate::record::encode_unified_function_row(&key, &row)?,
            bytes
        );
        let storage = crate::unified_record_proto_json(&package.manifest, "functions", &key, &row)
            .map(|_| ());
        package
            .tables
            .get_mut("functions")
            .unwrap()
            .insert(key, row);
        let owner = Some("bootstrap_rust_compiller");
        for outcome in [
            storage,
            crate::Graph::from_named_package(&package, owner).map(|_| ()),
            crate::Graph::from_linked_package(&package, owner).map(|_| ()),
        ] {
            assert!(outcome.is_err_and(|error| error
                .to_string()
                .contains("counted renderer is available only for comparison")));
        }
        Ok(())
    }

    #[test]
    fn reconstructs_semantic_identity_from_canonical_named_source() {
        let signature = signature();
        let requirements = requirements();
        let source = syn::parse_str(SOURCE).unwrap();
        let original = project(&signature, &source, &requirements, SizeSpelling::Active).unwrap();
        let named =
            crate::named_function_text::NamedFunctionText::render_frame_validator_candidate(
                &source,
            )
            .unwrap();
        let rebuilt = project(
            &signature,
            &syn::parse_str(&named).unwrap(),
            &requirements,
            SizeSpelling::Active,
        )
        .unwrap();
        assert_eq!(
            rebuilt.body.body_hash().unwrap(),
            original.body.body_hash().unwrap()
        );
        let rename = named
            .replace("let mut output", "let mut rendered")
            .replace("(output,", "(rendered,")
            .replace("\n    output\n", "\n    rendered\n");
        let renamed = project(
            &signature,
            &syn::parse_str(&rename).unwrap(),
            &requirements,
            SizeSpelling::Active,
        )
        .unwrap();
        assert_eq!(
            renamed.body.body_hash().unwrap(),
            original.body.body_hash().unwrap()
        );
        let change = named.replace("helper zero", "helper start");
        let changed = project(
            &signature,
            &syn::parse_str(&change).unwrap(),
            &requirements,
            SizeSpelling::Active,
        )
        .unwrap();
        assert_ne!(
            changed.body.body_hash().unwrap(),
            original.body.body_hash().unwrap()
        );
    }

    #[test]
    fn rejects_unsupported_source_and_binds_each_requirement() {
        let signature = signature();
        let requirements = requirements();
        for (before, after) in [
            ("slice::len(input)", "unknown::len(input)"),
            ("let mut output", "let output"),
            ("(length - 4) / 5", "length % 5"),
            ("let count: USize", "let count: Usize"),
            ("index += 1", "index += 2"),
            ("hex[(first / 16) as USize]", "hex[first / 16]"),
        ] {
            let changed = SOURCE.replace(before, after);
            assert_ne!(changed, SOURCE);
            assert!(
                project(
                    &signature,
                    &syn::parse_str(&changed).unwrap(),
                    &requirements,
                    SizeSpelling::Active
                )
                .is_err(),
                "{after}"
            );
        }
        let source = syn::parse_str(SOURCE).unwrap();
        let original = project(&signature, &source, &requirements, SizeSpelling::Active).unwrap();
        let unused = syn::parse_str("{ return stdlib::to_vec(b\"\"); }").unwrap();
        assert!(
            project(&signature, &unused, &requirements, SizeSpelling::Active).is_err_and(|error| {
                error
                    .to_string()
                    .contains("does not use both vector requirements")
            })
        );
        let mut wrong = requirements.clone();
        wrong.swap(0, 1);
        assert!(project(&signature, &source, &wrong, SizeSpelling::Active).is_err());
        let [_, mut append] = requirements.clone();
        append.required_contract_hash = "cd".repeat(32);
        assert!(project(
            &signature,
            &source,
            &[requirements[0].clone(), append.clone()],
            SizeSpelling::Active
        )
        .is_err());
        append.required_interface_hash = crate::semantic_identity::interface_hash(
            &append.qualified_interface,
            &append.required_contract_hash,
            &append.function_signature_hash,
        )
        .unwrap();
        let replaced = project(
            &signature,
            &source,
            &[requirements[0].clone(), append],
            SizeSpelling::Active,
        )
        .unwrap();
        assert_ne!(
            replaced.body.body_hash().unwrap(),
            original.body.body_hash().unwrap()
        );
    }
}
