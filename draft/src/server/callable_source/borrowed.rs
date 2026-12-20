//! Resolve exact, portable byte-slice calls for the linked comparison.
//! The immutable caller names the implementation and contract directly.
use super::{
    canonical, diagnostic, shared_byte_string, unparenthesized, validation, ArgumentRole, AuthoredExpression,
    BodyType, DirectCall, Expr, Lower, OwnerBorrow, OwnerKind, Result, ScalarType,
};
use crate::{changes, native};
use canonical::DirectCallSignature;
use syn::{spanned::Spanned, Block, ExprCall, ExprIf, Pat, Stmt};

/// Decode the complete shared byte view without admitting partial or mutable views.
fn complete_static_view(value: &Expr) -> Option<AuthoredExpression> {
    let Expr::Lit(syn::ExprLit { attrs, lit: syn::Lit::ByteStr(bytes) }) =
        super::full_shared_view(unparenthesized(value))?
    else { return None; };
    (attrs.is_empty() && bytes.suffix().is_empty()).then(|| AuthoredExpression::ByteString(bytes.value()))
}

impl Lower<'_> {
    /// Preserve both rejection paths of the exact checked record stride.
    pub(super) fn checked_frame_offset(&self, branch: &syn::ExprMatch) -> Result<Option<(AuthoredExpression, BodyType)>> {
        use canonical::{AuthoredPattern as P, AuthoredStatement as S, AuthoredValueArm, Comparison, ConversionMode, ScalarCallSignature};
        use quote::ToTokens;
        use ScalarType::{Bool, I32, Usize};

        let Expr::Call(call) = unparenthesized(&branch.expr) else { return Ok(None); };
        let Some(Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(pin), .. })) = call.args.first() else { return Ok(None); };
        if !matches!(pin.value().as_str(), canonical::ACTIVE_BOOTSTRAP_STRIDE | canonical::ARCHIVED_BOOTSTRAP_STRIDE) {
            return Ok(None);
        }
        let error = || diagnostic(branch.span(), "expected the exact checked frame offset with both rejection paths");
        let Expr::Path(callee) = call.func.as_ref() else { return Err(error()); };
        let [implementation, contract, argument] = call.args.iter().collect::<Vec<_>>().try_into().map_err(|_| error())?;
        let implementation = super::literal_hash(Some(implementation), call.span(), "stride implementation")?;
        let contract = super::literal_hash(Some(contract), call.span(), "stride contract")?;
        let source = format!("match () {{ Ok(value) if value >= 0 => value as {}, _ => return false }}", self.size_cast);
        let expected: syn::ExprMatch = syn::parse_str(&source).map_err(validation)?;
        if !branch.attrs.is_empty() || !call.attrs.is_empty() || self.binding_path(callee)? != "call"
            || self.result != BodyType::Scalar(Bool) || contract != canonical::BOOTSTRAP_LENGTH_CONTRACT
            || self.package.is_unified_profile() != (implementation == canonical::ACTIVE_BOOTSTRAP_STRIDE)
            || branch.arms.len() != expected.arms.len()
            || branch.arms.iter().zip(&expected.arms).any(|(actual, exact)| {
                !actual.attrs.is_empty()
                    || actual.pat.to_token_stream().to_string() != exact.pat.to_token_stream().to_string()
                    || actual.guard.as_ref().map(|(_, expr)| expr.to_token_stream().to_string())
                        != exact.guard.as_ref().map(|(_, expr)| expr.to_token_stream().to_string())
                    || actual.body.to_token_stream().to_string() != exact.body.to_token_stream().to_string()
            })
        {
            return Err(error());
        }
        let Expr::Cast(cast) = unparenthesized(argument) else { return Err(error()); };
        let (Expr::Path(index), syn::Type::Path(target)) = (unparenthesized(&cast.expr), cast.ty.as_ref())
        else { return Err(error()); };
        if !cast.attrs.is_empty() || !index.attrs.is_empty() || target.qself.is_some() || !target.path.is_ident("I32") {
            return Err(error());
        }
        let index = self.binding_path(index)?;
        if !self.slot(&index).is_some_and(|slot| slot.ty == BodyType::Scalar(Usize)) {
            return Err(error());
        }
        let row = self.package.tables["functions"].get(&implementation)
            .ok_or_else(|| validation("missing exact checked stride provider"))?;
        let signature = self.package.function_signature(row).map_err(validation)?;
        native::check_direct_target(row)?;
        changes::check_exact_function_contract(self.package, &contract)?;
        if row["provided_contract_hash"] != contract
            || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != "(index: I32) -> I32"
        {
            return Err(error());
        }
        if self.package.is_unified_profile() {
            llmlang_spg::semantic_identity::SemanticFunction::from_row(&implementation, row).map_err(validation)?;
        } else if changes::function_identity(&signature.typed, &row["canonical_body"], &contract, ("", ""))? != implementation {
            return Err(error());
        }

        let convert = |source, target, name| AuthoredExpression::IntegerConversion {
            source, target, mode: ConversionMode::Proof, operand: Box::new(AuthoredExpression::Name(name)),
        };
        let ty = BodyType::Scalar(Usize);
        let reject = S::Return(AuthoredExpression::Bool(false));
        Ok(Some((AuthoredExpression::ValueMatch {
            ty: ty.clone(),
            scrutinee: Box::new(AuthoredExpression::DirectCall {
                reference: DirectCall { impl_hash: implementation, required_contract_hash: contract },
                signature: DirectCallSignature::Checked {
                    checked_scalar: ScalarCallSignature { parameters: vec![I32], result: I32 },
                },
                arguments: vec![convert(Usize, I32, index)],
            }),
            arms: vec![
                AuthoredValueArm {
                    pattern: P::Ok(Box::new(P::Binding("value".into()))), guard: None,
                    statements: vec![S::If {
                        condition: AuthoredExpression::Compare {
                            operator: Comparison::Less,
                            left: Box::new(AuthoredExpression::Name("value".into())),
                            right: Box::new(AuthoredExpression::Integer { ty: I32, value: "0".into() }),
                        },
                        then_branch: vec![reject.clone()], else_branch: Vec::new(),
                    }],
                    value: convert(I32, Usize, "value".into()),
                },
                AuthoredValueArm {
                    pattern: P::Err(Box::new(P::Wildcard)), guard: None,
                    statements: vec![reject], value: AuthoredExpression::Bool(false),
                },
            ],
        }, ty)))
    }

    /// Use the same offset that the preceding checked stride widened from I32.
    pub(super) fn checked_frame_read(
        &mut self, call: &ExprCall, previous: Option<&canonical::AuthoredStatement>,
    ) -> Result<Option<(AuthoredExpression, BodyType)>> {
        use canonical::{AuthoredStatement, ConversionMode};
        let Some(Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(pin), .. })) = call.args.first() else { return Ok(None); };
        if pin.value() != canonical::ACTIVE_BOOTSTRAP_SIGNED_READ || !self.package.is_unified_profile() {
            return Ok(None);
        }
        let [implementation, contract, input, offset] = call.args.iter().collect::<Vec<_>>().try_into()
            .map_err(|_| diagnostic(call.span(), "signed byte call requires two arguments"))?;
        let Expr::Cast(cast) = unparenthesized(offset) else { return Ok(None); };
        let (Expr::Path(base), syn::Type::Path(target), Expr::Path(callee)) =
            (unparenthesized(&cast.expr), cast.ty.as_ref(), call.func.as_ref())
        else { return Ok(None); };
        if !cast.attrs.is_empty() || !call.attrs.is_empty() || target.qself.is_some() || !target.path.is_ident("I32")
            || self.binding_path(callee)? != "call" || self.result != BodyType::Scalar(ScalarType::Bool)
        {
            return Ok(None);
        }
        let name = self.binding_path(base)?;
        if !matches!(previous, Some(AuthoredStatement::Let { name: offset, initializer: AuthoredExpression::ValueMatch { scrutinee, .. }, .. })
            if *offset == name && matches!(scrutinee.as_ref(), AuthoredExpression::DirectCall {
                reference, signature: DirectCallSignature::Checked { .. }, ..
            } if reference.impl_hash == canonical::ACTIVE_BOOTSTRAP_STRIDE))
            || !self.slot(&name).is_some_and(|slot| !slot.mutable && slot.ty == BodyType::Scalar(ScalarType::Usize))
        {
            return Ok(None);
        }
        let implementation = super::literal_hash(Some(implementation), call.span(), "byte reader implementation")?;
        let contract = super::literal_hash(Some(contract), call.span(), "byte reader contract")?;
        let row = self.package.tables["functions"].get(&implementation)
            .ok_or_else(|| validation("missing exact signed byte reader"))?;
        let declaration = self.package.function_signature(row).map_err(validation)?;
        let narrowed = AuthoredExpression::IntegerConversion {
            source: ScalarType::Usize, target: ScalarType::I32, mode: ConversionMode::Proof,
            operand: Box::new(AuthoredExpression::Name(name)),
        };
        self.unified_signed_byte_call(call, &implementation, &contract, &[input, offset], row, &declaration, Some(narrowed))
    }

    /// Narrow the exact reader's result after its negative sentinel exits.
    pub(super) fn guarded_frame_opcode(
        &self, cast: &syn::ExprCast, statements: &[canonical::AuthoredStatement],
    ) -> Result<Option<(AuthoredExpression, BodyType)>> {
        use canonical::{AuthoredStatement as S, Comparison, ConversionMode};
        use ScalarType::{I32, U8};
        let (Expr::Path(source), syn::Type::Path(target)) = (unparenthesized(&cast.expr), cast.ty.as_ref())
        else { return Ok(None); };
        if !cast.attrs.is_empty() || target.qself.is_some() || !target.path.is_ident("U8") {
            return Ok(None);
        }
        let [.., S::Let { name: selected, initializer: AuthoredExpression::DirectCall { reference, arguments, .. }, .. },
            S::If { condition: AuthoredExpression::Compare { operator: Comparison::Less, left, right }, then_branch, else_branch }]
            = statements else { return Ok(None); };
        let name = self.binding_path(source)?;
        if *selected != name || reference.impl_hash != canonical::ACTIVE_BOOTSTRAP_SIGNED_READ
            || reference.required_contract_hash != canonical::BOOTSTRAP_LENGTH_CONTRACT
            || !matches!(arguments.as_slice(), [_, AuthoredExpression::IntegerConversion {
                source: ScalarType::Usize, target: I32, mode: ConversionMode::Proof, ..
            }])
            || !matches!(left.as_ref(), AuthoredExpression::Name(tested) if *tested == name)
            || !matches!(right.as_ref(), AuthoredExpression::Integer { ty: I32, value } if value == "0")
            || !matches!(then_branch.as_slice(), [S::Return(AuthoredExpression::Bool(false))])
            || !else_branch.is_empty()
            || !self.slot(&name).is_some_and(|slot| !slot.mutable && slot.ty == BodyType::Scalar(I32))
        {
            return Ok(None);
        }
        Ok(Some((AuthoredExpression::IntegerConversion {
            source: I32, target: U8, mode: ConversionMode::Proof, operand: Box::new(AuthoredExpression::Name(name)),
        }, BodyType::Scalar(U8))))
    }

    /// Observe both archived capacity calls before testing their joined flags.
    pub(super) fn checked_capacity_pair(&mut self, branch: &syn::ExprMatch) -> Result<Option<canonical::AuthoredStatement>> {
        use canonical::{AuthoredValueArm, AuthoredPattern, AuthoredStatement as S, Comparison, ScalarCallSignature};
        use quote::ToTokens;
        let Expr::Tuple(tuple) = unparenthesized(&branch.expr) else { return Ok(None); };
        if !tuple.elems.iter().any(|entry| matches!(unparenthesized(entry), Expr::Call(call)
            if matches!(call.args.first(), Some(Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(pin), .. }))
                if matches!(pin.value().as_str(), canonical::ACTIVE_BOOTSTRAP_CAPACITY | canonical::ARCHIVED_BOOTSTRAP_CAPACITY))))
        {
            return Ok(None);
        }
        let error = || diagnostic(branch.span(), "expected the exact eager pair of checked capacity calls");
        let [first, second] = tuple.elems.iter().collect::<Vec<_>>().try_into().map_err(|_| error())?;
        let [accepted, rejected] = branch.arms.as_slice() else { return Err(error()); };
        let success_pattern: Pat = syn::parse_quote!((Ok(1), Ok(1)));
        let success_value: Expr = syn::parse_quote!(());
        let failure_value: Expr = syn::parse_quote!(return false);
        if !branch.attrs.is_empty() || !tuple.attrs.is_empty()
            || self.result != BodyType::Scalar(ScalarType::Bool)
            || branch.arms.iter().any(|arm| arm.guard.is_some() || !arm.attrs.is_empty())
            || accepted.pat.to_token_stream().to_string() != success_pattern.to_token_stream().to_string()
            || accepted.body.to_token_stream().to_string() != success_value.to_token_stream().to_string()
            || !matches!(&rejected.pat, Pat::Wild(wild) if wild.attrs.is_empty())
            || rejected.body.to_token_stream().to_string() != failure_value.to_token_stream().to_string()
        {
            return Err(error());
        }
        let parts = |entry: &Expr, first: bool| -> Result<(DirectCall, String)> {
            let Expr::Call(call) = unparenthesized(entry) else { return Err(error()); };
            let Expr::Path(callee) = call.func.as_ref() else { return Err(error()); };
            if !call.attrs.is_empty() || self.binding_path(callee)? != "call" {
                return Err(error());
            }
            let [pin, contract, left, right] = call.args.iter().collect::<Vec<_>>().try_into().map_err(|_| error())?;
            let pin = super::literal_hash(Some(pin), call.span(), "capacity implementation")?;
            let contract = super::literal_hash(Some(contract), call.span(), "capacity contract")?;
            if !matches!(pin.as_str(), canonical::ACTIVE_BOOTSTRAP_CAPACITY | canonical::ARCHIVED_BOOTSTRAP_CAPACITY)
                || contract != canonical::BOOTSTRAP_LENGTH_CONTRACT
                || self.package.is_unified_profile() != (pin == canonical::ACTIVE_BOOTSTRAP_CAPACITY)
            {
                return Err(error());
            }
            let (size, limit, expected) = if first { (right, left, 9) } else { (left, right, 1284) };
            let Expr::Path(size) = unparenthesized(size) else { return Err(error()); };
            if !matches!(unparenthesized(limit), Expr::Lit(syn::ExprLit { attrs, lit: syn::Lit::Int(n) })
                if attrs.is_empty() && n.suffix() == "i32" && n.base10_parse::<i32>().ok() == Some(expected))
            {
                return Err(error());
            }
            let size = self.binding_path(size)?;
            if !self.slot(&size).is_some_and(|slot| !slot.mutable && slot.ty == BodyType::Scalar(ScalarType::I32)) {
                return Err(error());
            }
            Ok((DirectCall { impl_hash: pin, required_contract_hash: contract }, size))
        };
        let (reference, size) = parts(first, true)?;
        if parts(second, false)? != (reference.clone(), size.clone()) {
            return Err(error());
        }
        let row = self.package.tables["functions"].get(&reference.impl_hash)
            .ok_or_else(|| validation("missing exact checked capacity provider"))?;
        let signature = self.package.function_signature(row).map_err(validation)?;
        native::check_direct_target(row)?;
        changes::check_exact_function_contract(self.package, &reference.required_contract_hash)?;
        if row["provided_contract_hash"] != reference.required_contract_hash
            || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
                != "(length: I32, capacity: I32) -> I32"
        {
            return Err(error());
        }
        if self.package.is_unified_profile() {
            llmlang_spg::semantic_identity::SemanticFunction::from_row(&reference.impl_hash, row).map_err(validation)?;
        } else if changes::function_identity(&signature.typed, &row["canonical_body"], &reference.required_contract_hash, ("", ""))?
            != reference.impl_hash
        {
            return Err(error());
        }
        let boolean = BodyType::Scalar(ScalarType::Bool);
        let name = |value: &str| Box::new(AuthoredExpression::Name(value.into()));
        let number = |value: &str| AuthoredExpression::Integer { ty: ScalarType::I32, value: value.into() };
        let observed = |flag: &str, arguments| S::Let {
            name: flag.into(), ty: boolean.clone(),
            initializer: AuthoredExpression::ValueMatch {
                ty: boolean.clone(),
                scrutinee: Box::new(AuthoredExpression::DirectCall {
                    reference: reference.clone(), arguments,
                    signature: DirectCallSignature::Checked {
                        checked_scalar: ScalarCallSignature { parameters: vec![ScalarType::I32; 2], result: ScalarType::I32 },
                    },
                }),
                arms: vec![
                    AuthoredValueArm {
                        pattern: AuthoredPattern::Ok(Box::new(AuthoredPattern::Binding("$capacity_value".into()))),
                        guard: None, statements: Vec::new(), value: AuthoredExpression::Compare {
                            operator: Comparison::Equal, left: name("$capacity_value"), right: Box::new(number("1")),
                        },
                    },
                    AuthoredValueArm {
                        pattern: AuthoredPattern::Err(Box::new(AuthoredPattern::Wildcard)),
                        guard: None, statements: Vec::new(), value: AuthoredExpression::Bool(false),
                    },
                ],
            },
        };
        Ok(Some(S::Block(vec![
            observed("$capacity_minimum", vec![number("9"), *name(&size)]),
            observed("$capacity_maximum", vec![*name(&size), number("1284")]),
            S::If {
                condition: AuthoredExpression::LogicalNot { operand: Box::new(AuthoredExpression::LogicalAnd {
                    left: name("$capacity_minimum"), right: name("$capacity_maximum"),
                }) },
                then_branch: vec![S::Return(AuthoredExpression::Bool(false))], else_branch: Vec::new(),
            },
        ])))
    }

    /// Project ordered static byte views, evaluating a guard only on a matching byte.
    pub(super) fn shared_byte_match(
        &mut self, branch: &syn::ExprMatch,
    ) -> Result<Option<(AuthoredExpression, BodyType)>> {
        use canonical::{AuthoredStatement, Comparison};
        if !branch.arms.iter().any(|arm| complete_static_view(&arm.body).is_some()) {
            return Ok(None);
        }
        let error = || diagnostic(branch.span(), "expected an ordered match over a U8 binding with static byte views");
        let [cases @ .., fallback] = branch.arms.as_slice() else { return Err(error()); };
        let Expr::Path(path) = unparenthesized(&branch.expr) else { return Err(error()); };
        let name = self.binding_path(path)?;
        if !branch.attrs.is_empty() || cases.is_empty()
            || !self.slot(&name).is_some_and(|slot| !slot.mutable && slot.ty == BodyType::Scalar(ScalarType::U8))
            || !fallback.attrs.is_empty() || fallback.guard.is_some()
            || !matches!(&fallback.pat, Pat::Wild(wild) if wild.attrs.is_empty())
        {
            return Err(error());
        }
        let shared = canonical::parse_body_type_annotation("ByteSlice").map_err(validation)?;
        let equal_byte = |pattern: &Pat| {
            let Pat::Lit(syn::ExprLit { attrs, lit: syn::Lit::Byte(byte) }) = pattern else {
                return Err(diagnostic(pattern.span(), "expected a byte literal in a static byte view match"));
            };
            if !attrs.is_empty() {
                return Err(error());
            }
            Ok(AuthoredExpression::Compare {
                operator: Comparison::Equal,
                left: Box::new(AuthoredExpression::Name(name.clone())),
                right: Box::new(AuthoredExpression::Integer { ty: ScalarType::U8, value: byte.value().to_string() }),
            })
        };
        let mut arms = Vec::with_capacity(cases.len());
        for arm in cases {
            if !arm.attrs.is_empty() {
                return Err(error());
            }
            let mut condition = if let Pat::Or(pattern) = &arm.pat {
                if !pattern.attrs.is_empty() {
                    return Err(error());
                }
                let mut alternatives = pattern.cases.iter().map(equal_byte);
                let first = alternatives.next().ok_or_else(error)??;
                alternatives.try_fold(first, |left, right| -> Result<_> {
                    Ok(AuthoredExpression::LogicalOr { left: Box::new(left), right: Box::new(right?) })
                })?
            } else {
                equal_byte(&arm.pat)?
            };
            if let Some((_, guard)) = &arm.guard {
                let (guard, ty) = self.expr(guard)?;
                if ty != BodyType::Scalar(ScalarType::Bool) {
                    return Err(error());
                }
                condition = AuthoredExpression::LogicalAnd { left: Box::new(condition), right: Box::new(guard) };
            }
            arms.push((condition, complete_static_view(&arm.body).ok_or_else(error)?));
        }
        let (mut selection, mut miss_check) = if let Some(fallback) = complete_static_view(&fallback.body) {
            (fallback, Vec::new())
        } else {
            let Expr::Return(exit) = unparenthesized(&fallback.body) else { return Err(error()); };
            let Some(value) = &exit.expr else { return Err(error()); };
            let Expr::Call(call) = unparenthesized(value) else { return Err(error()); };
            let Expr::Path(callee) = unparenthesized(&call.func) else { return Err(error()); };
            let Some(Expr::Lit(syn::ExprLit { attrs, lit: syn::Lit::ByteStr(bytes) })) =
                call.args.first().map(unparenthesized)
            else { return Err(error()); };
            if !exit.attrs.is_empty() || !call.attrs.is_empty() || !callee.attrs.is_empty()
                || callee.qself.is_some() || native::call_spelling(&callee.path) != "stdlib::to_vec"
                || call.args.len() != 1 || !attrs.is_empty() || !bytes.suffix().is_empty()
                || !bytes.value().is_empty() || cases.len() < 2
                || cases.iter().any(|arm| arm.guard.is_some())
            {
                return Err(error());
            }
            let (returned, ty) = self.expr(value)?;
            if ty != self.result {
                return Err(error());
            }
            let (condition, last_value) = arms.pop().ok_or_else(error)?;
            // On the last remaining arm, reject a miss before binding its view.
            // Each join still ends in a shared value on its continuing path.
            (last_value, vec![AuthoredStatement::If {
                condition: AuthoredExpression::LogicalNot { operand: Box::new(condition) },
                then_branch: vec![AuthoredStatement::Return(returned)],
                else_branch: Vec::new(),
            }])
        };
        for (condition, value) in arms.into_iter().rev() {
            selection = AuthoredExpression::ValueIf {
                ty: shared.clone(), condition: Box::new(condition),
                then_statements: Vec::new(), then_value: Box::new(value),
                else_statements: std::mem::take(&mut miss_check), else_value: Box::new(selection),
            };
        }
        Ok(Some((selection, shared)))
    }

    /// Split the renderer's fixed tuple patterns after capturing both operands in order.
    pub(super) fn renderer_header_choice(
        &mut self, choice: &ExprIf,
    ) -> Result<Option<(AuthoredExpression, BodyType)>> {
        use canonical::{AuthoredStatement, Comparison};
        let Some((_, otherwise)) = &choice.else_branch else { return Ok(None); };
        let Expr::Block(otherwise) = unparenthesized(otherwise) else { return Ok(None); };
        let [Stmt::Expr(otherwise_value, None)] = otherwise.block.stmts.as_slice() else { return Ok(None); };
        let Expr::Match(branch) = unparenthesized(otherwise_value) else { return Ok(None); };
        let Expr::Tuple(tuple) = unparenthesized(&branch.expr) else { return Ok(None); };
        let error = || diagnostic(choice.span(), "expected a renderer header choice with ordered static byte branches");
        if !choice.attrs.is_empty() || !otherwise.attrs.is_empty() || otherwise.label.is_some()
            || !branch.attrs.is_empty() || !tuple.attrs.is_empty() || tuple.elems.len() != 2
            || branch.arms.len() != 6
        {
            return Err(error());
        }
        let [Stmt::Expr(reads_value, None)] = choice.then_branch.stmts.as_slice() else { return Err(error()); };
        let reads_value = complete_static_view(reads_value).ok_or_else(error)?;
        let (reads, reads_type) = self.expr(&choice.cond)?;
        let (helper, helper_type) = self.expr(&tuple.elems[0])?;
        let (arity, arity_type) = self.expr(&tuple.elems[1])?;
        let boolean = BodyType::Scalar(ScalarType::Bool);
        let byte = BodyType::Scalar(ScalarType::U8);
        if reads_type != boolean || helper_type != boolean || arity_type != byte {
            return Err(error());
        }
        let shared = canonical::parse_body_type_annotation("ByteSlice").map_err(validation)?;
        let mut arms = Vec::with_capacity(6);
        for (index, arm) in branch.arms.iter().enumerate() {
            let Pat::Tuple(pattern) = &arm.pat else { return Err(error()); };
            if arm.guard.is_some() || !arm.attrs.is_empty() || !pattern.attrs.is_empty()
                || pattern.elems.len() != 2
                || !matches!(&pattern.elems[0], Pat::Lit(literal)
                    if literal.attrs.is_empty() && matches!(&literal.lit, syn::Lit::Bool(value)
                        if value.value == (index < 3)))
            {
                return Err(error());
            }
            match (index % 3, &pattern.elems[1]) {
                (2, Pat::Wild(wild)) if wild.attrs.is_empty() => {}
                (expected @ (0 | 1), Pat::Lit(literal)) if literal.attrs.is_empty()
                    && matches!(&literal.lit, syn::Lit::Int(value)
                        if value.suffix().is_empty() && value.base10_parse::<usize>().ok() == Some(expected)) =>
                {}
                _ => return Err(error()),
            }
            arms.push(complete_static_view(&arm.body).ok_or_else(error)?);
        }
        // These names cannot appear in source. Captures stay inside the reads=false arm.
        let helper_name = "$header_helper".to_owned();
        let arity_name = "$header_arity".to_owned();
        let at_arity = |value: &str, then_value, else_value| AuthoredExpression::ValueIf {
            ty: shared.clone(),
            condition: Box::new(AuthoredExpression::Compare {
                operator: Comparison::Equal,
                left: Box::new(AuthoredExpression::Name(arity_name.clone())),
                right: Box::new(AuthoredExpression::Integer { ty: ScalarType::U8, value: value.to_owned() }),
            }),
            then_statements: Vec::new(), then_value: Box::new(then_value),
            else_statements: Vec::new(), else_value: Box::new(else_value),
        };
        let [helper_zero, helper_one, helper_many, scalar_zero, scalar_one, scalar_many] =
            arms.try_into().map_err(|_| error())?;
        let selection = AuthoredExpression::ValueIf {
            ty: shared.clone(), condition: Box::new(AuthoredExpression::Name(helper_name.clone())),
            then_statements: Vec::new(),
            then_value: Box::new(at_arity("0", helper_zero, at_arity("1", helper_one, helper_many))),
            else_statements: Vec::new(),
            else_value: Box::new(at_arity("0", scalar_zero, at_arity("1", scalar_one, scalar_many))),
        };
        Ok(Some((AuthoredExpression::ValueIf {
            ty: shared.clone(), condition: Box::new(reads), then_statements: Vec::new(),
            then_value: Box::new(reads_value),
            else_statements: vec![
                AuthoredStatement::Let { name: helper_name, ty: boolean, initializer: helper },
                AuthoredStatement::Let { name: arity_name, ty: byte, initializer: arity },
            ],
            else_value: Box::new(selection),
        }, shared)))
    }

    /// Project a shared view of the selected whole byte literal.
    pub(super) fn borrowed_byte_choice(&mut self, choice: &ExprIf) -> Result<(AuthoredExpression, BodyType)> {
        let unsupported = || diagnostic(choice.span(), "expression outside the callable-source fragment");
        let Some((_, otherwise)) = &choice.else_branch else { return Err(unsupported()) };
        let Expr::Block(otherwise) = unparenthesized(otherwise) else { return Err(unsupported()) };
        if !choice.attrs.is_empty() || !otherwise.attrs.is_empty() || otherwise.label.is_some() {
            return Err(unsupported());
        }
        let literal = |block: &Block| {
            let [Stmt::Expr(value, None)] = block.stmts.as_slice() else { return Err(unsupported()) };
            complete_static_view(value).map(Box::new).ok_or_else(unsupported)
        };
        let then_value = literal(&choice.then_branch)?;
        let else_value = literal(&otherwise.block)?;
        let supported_condition = match unparenthesized(&choice.cond) {
            Expr::Path(path) => path.attrs.is_empty() && path.qself.is_none()
                && path.path.get_ident().is_some(),
            Expr::Binary(test) => test.attrs.is_empty()
                && matches!(unparenthesized(&test.left), Expr::Path(_))
                && matches!(unparenthesized(&test.right), Expr::Lit(syn::ExprLit {
                    attrs, lit
                }) if attrs.is_empty() && (matches!(lit, syn::Lit::Byte(_))
                    || matches!(lit, syn::Lit::Int(number) if matches!(number.suffix(), "" | "usize")))),
            _ => false,
        };
        if !supported_condition {
            return Err(unsupported());
        }
        let (condition, test_type) = self.expr(&choice.cond)?;
        if test_type != BodyType::Scalar(ScalarType::Bool) {
            return Err(diagnostic(choice.cond.span(), "a shared byte literal choice requires a boolean condition"));
        }
        let ty = canonical::parse_body_type_annotation("ByteSlice").map_err(validation)?;
        Ok((AuthoredExpression::ValueIf {
            ty: ty.clone(),
            condition: Box::new(condition),
            then_statements: Vec::new(),
            then_value,
            else_statements: Vec::new(),
            else_value,
        }, ty))
    }

    pub(super) fn borrowed_direct_call(
        &mut self,
        call: &ExprCall,
        implementation: &str,
        required: &str,
        operands: &[&Expr],
    ) -> Result<Option<(AuthoredExpression, BodyType)>> {
        let row = self.package.tables["functions"]
            .get(implementation)
            .ok_or_else(|| validation("missing direct callee row"))?;
        let declaration = self.package.function_signature(row).map_err(validation)?;
        if self.package.is_unified_profile() {
            return self.unified_signed_byte_call(call, implementation, required, operands, row, &declaration, None);
        }
        if declaration.callable_kind() != llmlang_spg::CallableKind::Synchronous
            || declaration.typed.get("safety").is_some()
            || declaration.typed.get("type_parameters").is_some()
            || row["impl_hash"] != implementation
            || row["provided_contract_hash"] != required
            || changes::function_identity(&declaration.typed, &row["canonical_body"], required, ("", ""))?
                != implementation
        {
            return Err(validation("inconsistent direct byte callee or contract"));
        }
        native::check_direct_target(row)?;
        changes::check_exact_function_contract(self.package, required)?;
        let inputs =
            declaration.typed["parameters"].as_array().ok_or_else(|| validation("missing callee parameters"))?;
        let kinds: Vec<_> = inputs.iter().map(|p| p["type"].as_str().unwrap_or_default()).collect();
        let result = declaration.typed["result"].as_str().unwrap_or_default();
        // This signature is supported only for the observed portable length-field pin.
        let length_field = implementation == canonical::BOOTSTRAP_LENGTH_FIELD
            && required == canonical::BOOTSTRAP_LENGTH_CONTRACT
            && (kinds.as_slice(), result) == (&["ByteSlice", "Usize"][..], "Usize");
        let framing_order = implementation == canonical::BOOTSTRAP_BYTE_ORDER
            && required == canonical::BOOTSTRAP_LENGTH_CONTRACT
            && (kinds.as_slice(), result) == (&["ByteSlice", "ByteSlice"][..], "I32");
        let guard_operands = implementation == canonical::BOOTSTRAP_GUARD_OPERANDS
            && required == canonical::BOOTSTRAP_LENGTH_CONTRACT
            && (kinds.as_slice(), result) == (&["ByteSlice", "&mut [U8]"][..], "Bool");
        let packed_span = implementation == canonical::BOOTSTRAP_FIELD_SPAN
            && required == canonical::BOOTSTRAP_LENGTH_CONTRACT
            && (kinds.as_slice(), result) == (&["ByteSlice", "U8"][..], "U64");
        let verification_material = implementation == canonical::BOOTSTRAP_VERIFY_MATERIAL
            && required == canonical::BOOTSTRAP_LENGTH_CONTRACT
            && (kinds.as_slice(), result) == (&["ByteSlice", "ByteSlice"][..], "Bool");
        // The framing type renderer relies on these two archived provider pins.
        let wire_field = implementation == canonical::BOOTSTRAP_WIRE_FIELD
            && required == canonical::BOOTSTRAP_LENGTH_CONTRACT
            && (kinds.as_slice(), result) == (&["ByteSlice", "Usize"][..], "U64");
        let hex_validator = implementation == "a4a69c6cb551d3c3675afeae00a15f7e6c730d00656da5b21c37ad2bcbbcbf2c"
            && required == canonical::BOOTSTRAP_LENGTH_CONTRACT
            && (kinds.as_slice(), result) == (&["ByteSlice"][..], "Bool");
        let render_json = implementation == canonical::BOOTSTRAP_JSON_RENDERER
            && required == canonical::BOOTSTRAP_LENGTH_CONTRACT
            && (kinds.as_slice(), result) == (&["ByteSlice", "ByteSlice"][..], "ByteVec");
        let render_decimal = implementation == canonical::BOOTSTRAP_DECIMAL_RENDERER
            && required == canonical::BOOTSTRAP_LENGTH_CONTRACT
            && (kinds.as_slice(), result) == (&["U64", "Bool", "ByteSlice"][..], "ByteVec");
        let decode_varint = implementation == canonical::BOOTSTRAP_VARINT
            && required == canonical::BOOTSTRAP_LENGTH_CONTRACT
            && (kinds.as_slice(), result) == (&["ByteSlice"][..], "U64");
        let quoted_length = implementation == canonical::BOOTSTRAP_QUOTED_LENGTH
            && required == canonical::BOOTSTRAP_LENGTH_CONTRACT
            && (kinds.as_slice(), result) == (&["ByteSlice"][..], "Usize");
        let wire_span = implementation == canonical::BOOTSTRAP_WIRE_SPAN
            && required == canonical::BOOTSTRAP_LENGTH_CONTRACT
            && (kinds.as_slice(), result) == (&["ByteSlice", "Usize", "U8"][..], "U64");
        let identifier = implementation == canonical::BOOTSTRAP_IDENTIFIER
            && required == canonical::BOOTSTRAP_LENGTH_CONTRACT
            && (kinds.as_slice(), result) == (&["ByteSlice", "Bool"][..], "Bool");
        let scalar_frame = required == canonical::BOOTSTRAP_LENGTH_CONTRACT && matches!(
            (implementation, kinds.as_slice(), result),
            (canonical::BOOTSTRAP_SCALAR_FRAME_VALIDATOR, ["ByteSlice", "U8"], "Bool")
                | (canonical::BOOTSTRAP_SCALAR_FRAME_RENDERER, ["ByteSlice", "Bool", "U8"], "ByteVec")
        );
        if !scalar_frame && !identifier && !wire_span && !render_decimal && !decode_varint && !quoted_length && !wire_field && !hex_validator && !length_field && !framing_order && !guard_operands && !packed_span && !matches!(
            (kinds.as_slice(), result),
            (["ByteSlice"], "ByteVec")
                | (["ByteSlice", "ByteSlice"], "Bool" | "ByteVec")
                | (["ByteSlice", "Usize", "ByteSlice"], "Usize")
                | (["ByteSlice", "Usize"], "U8")
        ) {
            return Ok(None);
        }
        let parameters = kinds
            .into_iter()
            .map(canonical::parse_body_type_annotation)
            .collect::<llmlang_spg::Result<Vec<_>>>()
            .map_err(validation)?;
        let result = canonical::parse_body_type_annotation(result).map_err(validation)?;
        let signature = DirectCallSignature::borrowed(parameters, result.clone()).map_err(validation)?;
        let DirectCallSignature::Borrowed { parameters, argument_roles, .. } = &signature else {
            return Err(validation("missing borrowed signature"));
        };
        if operands.len() != parameters.len() {
            return Err(diagnostic(call.span(), "direct call argument count mismatch"));
        }
        let mut arguments = Vec::new();
        for (position, ((operand, expected), role)) in operands.iter().zip(parameters).zip(argument_roles).enumerate() {
            let operand = unparenthesized(operand);
            if *role == ArgumentRole::Exclusive {
                let Some(Expr::Path(path)) = super::complete_slice_view(operand, true) else {
                    return Err(diagnostic(operand.span(), "expected a complete exclusive view of the guard array"));
                };
                let name = self.binding_path(path)?;
                if !self.slot(&name).is_some_and(|slot| slot.mutable
                    && matches!(&slot.ty, BodyType::Array { element, length: 4 }
                        if **element == BodyType::Scalar(ScalarType::U8)))
                {
                    return Err(diagnostic(operand.span(), "expected a mutable four-byte guard array"));
                }
                arguments.push(AuthoredExpression::Name(name));
                continue;
            }
            if framing_order && position == 0 {
                let shared_range = match operand {
                    Expr::Reference(view) if self.bootstrap_comparison && view.attrs.is_empty()
                        && view.mutability.is_none() => match unparenthesized(&view.expr) {
                            Expr::Index(index) if matches!(unparenthesized(&index.index),
                                Expr::Range(range) if range.start.is_some() && range.end.is_some()) => Some(index),
                            _ => None,
                        },
                    _ => None,
                };
                let (window, actual) = if let Some(index) = shared_range {
                    self.range_view(index, false)?
                } else {
                    self.expr(operand)?
                };
                // The canonical direct-call checker binds an exclusive base
                // to the archived comparator's exact 32-byte shared loan.
                let temporary_shared = shared_range.is_some()
                    && matches!(&actual, BodyType::Sequence { element, role: canonical::BorrowRole::Exclusive }
                        if **element == BodyType::Scalar(ScalarType::U8));
                if !(actual == *expected || temporary_shared)
                    || !matches!(&window, AuthoredExpression::RangeSlice { end: Some(_), .. }) {
                    return Err(diagnostic(operand.span(), "byte order requires a bounded shared signature window"));
                }
                arguments.push(window);
                continue;
            }
            let bounded_json_window = render_json && matches!(operand, Expr::Reference(view)
                if matches!(unparenthesized(&view.expr), Expr::Index(index)
                    if matches!(unparenthesized(&index.index), Expr::Range(range)
                        if range.start.is_some() && range.end.is_some())));
            if (bounded_json_window || decode_varint || quoted_length) && position == 0 {
                let (window, actual) = self.expr(operand)?;
                if actual != *expected || !matches!(&window, AuthoredExpression::RangeSlice { end, .. }
                    if end.is_some() == render_json)
                {
                    return Err(diagnostic(operand.span(), "expected the archived framing input window"));
                }
                arguments.push(window);
                continue;
            }
            if wire_span && position == 2 {
                let (tag, actual) = self.expr(operand)?;
                if actual != *expected || !matches!(tag, AuthoredExpression::Integer { ty: ScalarType::U8, .. }) {
                    return Err(diagnostic(operand.span(), "expected a literal U8 wire tag"));
                }
                arguments.push(tag);
                continue;
            }
            if (render_decimal || identifier) && position == 1 {
                let (signed, actual) = self.expr(operand)?;
                if actual != *expected || !matches!(signed, AuthoredExpression::Bool(_)) {
                    return Err(diagnostic(operand.span(), "expected a literal framing flag"));
                }
                arguments.push(signed);
                continue;
            }
            if scalar_frame && *role == ArgumentRole::Value {
                let (value, actual) = self.expr(operand)?;
                if actual != *expected {
                    return Err(diagnostic(operand.span(), "wrong scalar frame argument type"));
                }
                arguments.push(value);
                continue;
            }
            if verification_material && position == 0
                && matches!(operand, Expr::Reference(view)
                    if view.attrs.is_empty() && view.mutability.is_none()
                    && matches!(unparenthesized(&view.expr), Expr::Index(index)
                        if matches!(unparenthesized(&index.index), Expr::Range(range) if range.end.is_some())))
            {
                let (window, actual) = self.expr(operand)?;
                if actual != *expected {
                    return Err(diagnostic(operand.span(), "verification requires a bounded shared key"));
                }
                arguments.push(window);
                continue;
            }
            if *role == ArgumentRole::Shared {
                if let Some(bytes) = shared_byte_string(operand) {
                    arguments.push(AuthoredExpression::ByteString(bytes));
                    continue;
                }
            }
            let (input, full_view) = match super::full_shared_view(operand) {
                Some(base) if *role == ArgumentRole::Shared => (base, true),
                _ => (operand, false),
            };
            if let Expr::Lit(syn::ExprLit { attrs, lit: syn::Lit::Int(n) }) = input {
                if *role == ArgumentRole::Value && attrs.is_empty() && matches!(n.suffix(), "" | "usize") {
                    arguments.push(AuthoredExpression::Integer {
                        ty: ScalarType::Usize,
                        value: n.base10_digits().into(),
                    });
                    continue;
                }
            }
            if let Expr::Array(array) = input {
                if full_view && array.attrs.is_empty() && array.elems.len() == 1 {
                    if let Expr::Path(path) = unparenthesized(&array.elems[0]) {
                        let name = self.binding_path(path)?;
                        if self.slot(&name).is_some_and(|slot| slot.ty == BodyType::Scalar(ScalarType::U8)) {
                            arguments.push(AuthoredExpression::ArrayLiteral {
                                elements: vec![AuthoredExpression::Name(name)],
                            });
                            continue;
                        }
                    }
                }
            }
            let Expr::Path(path) = input else {
                return Err(diagnostic(operand.span(), "expected a complete byte view or Usize input"));
            };
            let name = self.binding_path(path)?;
            let slot = self.slot(&name).ok_or_else(|| diagnostic(path.span(), "unbound direct input"))?;
            // Rust does not implicitly turn a vector value into a slice.
            // The canonical checker also checks the original owner binding.
            let compatible = if full_view {
                matches!(&slot.ty, BodyType::Owner {
                    kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned, element
                } if **element == BodyType::Scalar(ScalarType::U8))
                    || &slot.ty == expected
            } else {
                &slot.ty == expected
            };
            if !compatible {
                return Err(diagnostic(operand.span(), "invalid direct byte input or borrow"));
            }
            arguments.push(AuthoredExpression::Name(name));
        }
        let reference = DirectCall { impl_hash: implementation.into(), required_contract_hash: required.into() };
        Ok(Some((AuthoredExpression::DirectCall { reference, signature, arguments }, result)))
    }
    fn unified_signed_byte_call(
        &mut self, call: &ExprCall, implementation: &str, required: &str, operands: &[&Expr],
        row: &serde_json::Value, declaration: &llmlang_spg::FunctionSignature,
        narrowed: Option<AuthoredExpression>,
    ) -> Result<Option<(AuthoredExpression, BodyType)>> {
        use crate::unified_source;
        let kinds = &declaration.typed["parameters"];
        llmlang_spg::semantic_identity::SemanticFunction::from_row(implementation, row)
            .map_err(validation)?;
        native::check_direct_target(row)?;
        changes::check_exact_function_contract(self.package, required)?;
        if row["provided_contract_hash"] != required || declaration.callable_kind() != llmlang_spg::CallableKind::Synchronous
            || declaration.typed.get("safety").is_some() || declaration.typed.get("type_parameters").is_some()
        {
            return Err(validation("inconsistent exact unified callee or contract"));
        }
        if !kinds.as_array().is_some_and(|parameters| {
            parameters.iter().any(|parameter| parameter["type"] == "ByteSlice")
        }) {
            return Ok(None);
        }
        if required != canonical::BOOTSTRAP_LENGTH_CONTRACT
            || !matches!(kinds.as_array().map(Vec::as_slice),
                Some([input, offset]) if input["type"] == "ByteSlice" && offset["type"] == "I32")
            || declaration.typed["result"] != "I32"
        {
            return Err(validation("unsupported exact unified borrowed byte callee"));
        }
        let exact_body = match implementation {
            canonical::ACTIVE_BOOTSTRAP_SIGNED_READ =>
                unified_source::decode_row(self.package, row)?.body == llmlang_spg::named_function_text::signed_read_body(),
            canonical::ACTIVE_BOOTSTRAP_FRAME_LAYOUT =>
                crate::frame_layout::checked_row(self.package, row)?.is_some(),
            _ => false,
        };
        if !exact_body {
            return Err(validation("unsupported exact unified borrowed byte callee"));
        }
        let [input, offset] = operands else {
            return Err(diagnostic(call.span(), "signed byte call requires two arguments"));
        };
        let Expr::Path(path) = unparenthesized(input) else {
            return Err(diagnostic(input.span(), "signed byte call requires a shared byte binding"));
        };
        let name = self.binding_path(path)?;
        let shared = canonical::parse_body_type_annotation("ByteSlice").map_err(validation)?;
        let signed = BodyType::Scalar(ScalarType::I32);
        let (offset, offset_type) = match (narrowed, unparenthesized(offset)) {
            (Some(narrowed), _) => (narrowed, signed.clone()),
            (None, Expr::Cast(cast)) if cast.attrs.is_empty()
                && implementation == canonical::ACTIVE_BOOTSTRAP_FRAME_LAYOUT
                && matches!(cast.ty.as_ref(), syn::Type::Path(path)
                    if path.qself.is_none() && path.path.is_ident("I32")) =>
            {
                let (operand, ty) = self.expr(&cast.expr)?;
                if ty != BodyType::Scalar(ScalarType::Usize) {
                    return Err(diagnostic(cast.span(), "frame count narrowing requires USize"));
                }
                (AuthoredExpression::IntegerConversion {
                    source: ScalarType::Usize,
                    target: ScalarType::I32,
                    mode: canonical::ConversionMode::Proof,
                    operand: Box::new(operand),
                }, signed.clone())
            }
            (None, _) => self.expr(offset)?,
        };
        if !self.slot(&name).is_some_and(|slot| slot.ty == shared) || offset_type != signed {
            return Err(diagnostic(call.span(), "signed byte call requires a shared byte binding and an I32 argument"));
        }
        let signature = DirectCallSignature::borrowed(vec![shared, signed.clone()], signed.clone())
            .map_err(validation)?;
        let reference = DirectCall { impl_hash: implementation.into(), required_contract_hash: required.into() };
        Ok(Some((AuthoredExpression::DirectCall {
            reference, signature, arguments: vec![AuthoredExpression::Name(name), offset],
        }, signed)))
    }

}
