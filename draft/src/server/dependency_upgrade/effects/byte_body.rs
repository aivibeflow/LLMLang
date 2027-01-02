//! Direct ADR-076 summaries for synchronous byte bodies. This is deliberately
//! separate from the proof, provider, lowering and eligibility machinery.
use super::*;
use llmlang_spg::canonical_ast::{
    self as ast, BodyType as T,
    DirectCallSignature as Direct, Expression as E, OwnerBorrow, PackageCallSignature as Import,
    Pattern, Place, ScalarType as S, Statement as St, WordType,
};

const WIDTH: &str = "lang.type.u64";
const CLEANUP: &str = "lang.cleanup";

pub(super) fn covers(row: &Value) -> bool {
    let b = &row["canonical_body"]["body"];
    match b["kind"].as_str() {
        // A shared byte input may be paired with a separate output
        // slice or an exclusive allocation loan. Destination-only writers
        // have distinct receiver semantics outside this fragment.
        None if b["statements"].is_array() => b["parameters"].as_array().is_some_and(|params| {
            params.iter().any(|v| {
                matches!(
                    v.as_str(),
                    Some("Sequence<U8>" | "Allocation<U8>" | "Vector<U8>")
                )
            }) || matches!(
                b["result"].as_str(),
                Some("Vector<U8>" | "Allocation<U8>" | "Result<Allocation<U8>, U8>")
            )
        }),
        _ => false,
    }
}

// Select the changed inference context even if an additional operation
// keeps the row incomplete. Only the typed walk below derives features.
pub(super) fn context(row: &Value) -> &'static str {
    fn uses_and(node: &Value) -> bool {
        match node {
            Value::Object(fields) => node["kind"] == "bitwise_and" || fields.values().any(uses_and),
            Value::Array(items) => items.iter().any(uses_and),
            _ => false,
        }
    }
    if row["canonical_body"]["body"]["parameters"]
        .as_array()
        .is_some_and(|p| p.iter().any(|v| v == "&mut Allocation<U8>"))
    {
        "adr-076/direct-byte-loan/v1"
    } else if uses_and(&row["canonical_body"]["body"]["statements"]) {
        "adr-076/direct-byte-body/v2"
    } else {
        "adr-076/direct-byte-body/v1"
    }
}

fn unsupported(what: &str) -> ServerError {
    ServerError::new(
        "UnsupportedProfile",
        format!("unclassified byte body {what}"),
    )
}

fn annotation(v: &Value) -> Result<T> {
    if let Some(name) = v.as_str() {
        return ast::parse_unified_body_type_annotation_in(name, &[]).map_err(validation);
    }
    if let Some([ok, err]) = v["result"].as_array().map(Vec::as_slice) {
        if v.as_object().is_some_and(|m| m.len() == 1) {
            return Ok(T::Result(
                Box::new(annotation(ok)?),
                Box::new(annotation(err)?),
            ));
        }
    }
    Err(unsupported("signature type"))
}

pub(super) fn direct(
    package: &Package,
    row: &Value,
    flags: &mut BTreeSet<&'static str>,
) -> Result<()> {
    analyze(package, row, flags, None)
}

// Source-only closure inference needs the actual typed outgoing edges. Keep
// direct summaries unchanged for callers with other forms of dispatch.
#[derive(Default)]
pub(crate) struct SourceCalls {
    pub(crate) packages: BTreeSet<ast::PackageCall>,
    pub(crate) local: Vec<(ast::DirectCall, Direct)>,
}

pub(crate) fn vector_caller(
    package: &Package,
    row: &Value,
    flags: &mut BTreeSet<&'static str>,
) -> Result<SourceCalls> {
    if !covers(row) || !row["canonical_body"]["body"]["statements"].is_array() {
        return Err(unsupported("vector caller"));
    }
    let mut calls = SourceCalls::default();
    analyze(package, row, flags, Some(&mut calls))?;
    Ok(calls)
}

fn analyze(
    package: &Package,
    row: &Value,
    flags: &mut BTreeSet<&'static str>,
    calls: Option<&mut SourceCalls>,
) -> Result<()> {
    let decl = package.function_signature(row).map_err(validation)?;
    if decl.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || native::requires_unsafe_call(&package.manifest.language_version, &decl.typed, row)
        || !unified_source::is_unified_row(package, row)
        || decl.typed.get("type_parameters").is_some()
    {
        return Err(unsupported("effect or ABI"));
    }
    let value = &row["canonical_body"];
    let envelope: ast::AstEnvelope = serde_json::from_value(value.clone()).map_err(validation)?;
    envelope.validate().map_err(validation)?;
    walk_body(&decl, envelope.body, flags, calls)
}

fn walk_body(
    decl: &llmlang_spg::FunctionSignature,
    body: ast::ScalarBody,
    flags: &mut BTreeSet<&'static str>,
    calls: Option<&mut SourceCalls>,
) -> Result<()> {
    let params = decl.typed["parameters"]
        .as_array()
        .ok_or_else(|| unsupported("parameters"))?
        .iter()
        .map(|p| annotation(&p["type"]))
        .collect::<Result<Vec<_>>>()?;
    if body.callable_kind != ast::ScalarCallableKind::Synchronous
        || body.callable_form != ast::ScalarCallableForm::Ordinary
        || body.parameters != params
        || body.result != annotation(&decl.typed["result"])?
    {
        return Err(unsupported("declaration mismatch"));
    }
    let mut walk = Walk(flags, &params, calls);
    walk.signature(&params, &body.result)?;
    let mut owners = BTreeSet::new();
    for (i, ty) in params.iter().enumerate() {
        if matches!(ty, T::Option(_) | T::Result(..)) {
            return Err(unsupported("sum parameter"));
        }
        if owned(ty) {
            owners.insert(i as u32);
        }
    }
    walk.block(&body.statements, &owners, true)
}

fn owned(t: &T) -> bool {
    matches!(
        t,
        T::Owner {
            borrow: OwnerBorrow::Owned,
            ..
        }
    )
}

struct Walk<'a>(
    &'a mut BTreeSet<&'static str>,
    &'a [T],
    Option<&'a mut SourceCalls>,
);

impl Walk<'_> {
    fn scalar(&mut self, ty: S) -> Result<()> {
        match ty {
            S::Usize | S::U64 => {
                self.0.insert(WIDTH);
            }
            S::I64 => {
                self.0.insert("lang.type.i64");
            }
            S::Bool | S::U8 | S::U16 | S::U32 | S::I8 | S::I16 | S::I32 => {}
            S::UWord | S::IWord => return Err(unsupported("target word")),
        }
        Ok(())
    }

    fn word(&mut self, ty: WordType) -> Result<()> {
        match ty {
            WordType::I64 => self.scalar(S::I64),
            WordType::U64 => self.scalar(S::U64),
            WordType::U128 => Err(unsupported("U128 conversion")),
            WordType::U8
            | WordType::U16
            | WordType::U32
            | WordType::I8
            | WordType::I16
            | WordType::I32 => Ok(()),
        }
    }

    fn ty(&mut self, ty: &T) -> Result<()> {
        match ty {
            T::Unit => Ok(()),
            T::Scalar(s) => self.scalar(*s),
            T::Sequence { element, .. } | T::Array { element, .. } if !owned(element) => {
                self.ty(element)
            }
            T::Owner { element, .. } if **element == T::Scalar(S::U8) => Ok(()),
            T::Option(payload) => self.ty(payload),
            T::Result(ok, err) => {
                self.ty(ok)?;
                self.ty(err)
            }
            _ => Err(unsupported("type")),
        }
    }

    fn signature(&mut self, parameters: &[T], result: &T) -> Result<()> {
        parameters
            .iter()
            .chain([result])
            .try_for_each(|t| self.ty(t))
    }

    fn expr(&mut self, e: &E) -> Result<()> {
        self.value(e, false)
    }

    // Owner-producing calls are classified only at a binding or return.
    // A temporary passed to another operation could require its own cleanup.
    fn value(&mut self, e: &E, destination: bool) -> Result<()> {
        match e {
            E::Binding { .. } | E::Bool { .. } | E::ByteString { .. } => Ok(()),
            E::I64 { .. } => self.scalar(S::I64),
            E::Integer { ty, .. } => self.scalar(*ty),
            E::IntegerConversion {
                source,
                target,
                operand,
                ..
            } => {
                self.scalar(*source)?;
                self.scalar(*target)?;
                self.expr(operand)
            }
            E::WordCast {
                source,
                target,
                operand,
            } => {
                self.word(*source)?;
                self.word(*target)?;
                self.expr(operand)
            }
            E::Compare { left, right, .. }
            | E::CheckedArithmetic { left, right, .. }
            | E::BitwiseAnd { left, right }
            | E::BitwiseOr { left, right }
            | E::LogicalAnd { left, right }
            | E::LogicalOr { left, right } => {
                self.expr(left)?;
                self.expr(right)
            }
            E::LogicalNot { operand } | E::WordShift { operand, .. } => self.expr(operand),
            E::Len { owner } | E::Capacity { owner } | E::SliceLen { operand: owner } => {
                self.scalar(S::Usize)?;
                self.expr(owner)
            }
            E::Push { owner, value }
                if matches!(
                    owner.as_ref(),
                    E::Binding { id } if matches!(
                        self.1.get(*id as usize),
                        Some(T::Owner { borrow: OwnerBorrow::Exclusive, .. })
                    )
                ) =>
            {
                self.expr(owner)?;
                self.expr(value)
            }
            E::Index { base, index } => {
                self.scalar(S::Usize)?;
                self.expr(base)?;
                self.expr(index)
            }
            E::RangeSlice { base, start, end } => {
                self.scalar(S::Usize)?;
                self.expr(base)?;
                self.expr(start)?;
                if let Some(end) = end {
                    self.expr(end)?;
                }
                Ok(())
            }
            E::ArrayLiteral { elements, .. } => elements.iter().try_for_each(|e| self.expr(e)),
            E::DirectCall {
                signature,
                arguments,
                reference,
            } => {
                if let Some(calls) = &mut self.2 {
                    reference.validate().map_err(validation)?;
                    calls.local.push((reference.clone(), signature.clone()));
                }
                match signature {
                    Direct::Scalar(s) | Direct::Checked { checked_scalar: s } => {
                        for ty in s.parameters.iter().chain([&s.result]) {
                            self.scalar(*ty)?;
                        }
                    }
                    Direct::Borrowed {
                        parameters, result, ..
                    } => {
                        if parameters.iter().any(owned) || owned(result) && !destination {
                            return Err(unsupported("direct owner transfer"));
                        }
                        self.signature(parameters, result)?
                    }
                }
                arguments.iter().try_for_each(|e| self.expr(e))
            }
            E::PackageCall {
                signature,
                reference,
                arguments,
            } => {
                match signature {
                    Import::Specialized {
                        parameters, result, ..
                    } if Import::byte_vector(reference).map_err(validation)? == *signature => {
                        if let Some(calls) = &mut self.2 {
                            calls.packages.insert(reference.clone());
                        }
                        if owned(result) && !destination {
                            return Err(unsupported("temporary owner"));
                        }
                        self.signature(parameters, result)?
                    }
                    Import::BoundedAppend { .. }
                        if self.2.is_none()
                            && Import::bounded_byte_append(reference).map_err(validation)?
                                == *signature => {}
                    _ => return Err(unsupported("package call")),
                }
                arguments.iter().try_for_each(|e| self.expr(e))
            }
            _ => Err(unsupported("expression")),
        }
    }

    // The admitted calls borrow owners. The only moves in this fragment
    // are final transfers and exhaustive acquisition matches. Reject other
    // flows instead of inferring cleanup just from an owner in a signature.
    fn block(&mut self, statements: &[St], inherited: &BTreeSet<u32>, root: bool) -> Result<()> {
        let mut live = inherited.clone();
        let mut pending = None;
        for st in statements {
            if let Some(id) = pending.take() {
                let St::Match {
                    scrutinee: E::Binding { id: slot },
                    arms,
                    temporary: None,
                } = st
                else {
                    return Err(unsupported("reservation consumption"));
                };
                if *slot != id || arms.len() != 2 {
                    return Err(unsupported("reservation match"));
                }
                for arm in arms {
                    let mut branch = live.clone();
                    match &arm.pattern {
                        Pattern::Some { payload } => {
                            let Pattern::Binding { id } = **payload else {
                                return Err(unsupported("reservation binding"));
                            };
                            branch.insert(id);
                        }
                        Pattern::None => {}
                        _ => return Err(unsupported("reservation pattern")),
                    }
                    if !matches!(arm.statements.last(), Some(St::Return { .. })) {
                        return Err(unsupported("reservation exit"));
                    }
                    self.block(&arm.statements, &branch, false)?;
                }
                continue;
            }
            match st {
                St::Let {
                    id,
                    ty,
                    initializer,
                }
                | St::TempLet {
                    id,
                    ty,
                    initializer,
                } => {
                    self.ty(ty)?;
                    match ty {
                        T::Owner { .. }
                            if root
                                && owned(ty)
                                && matches!(st, St::Let { .. })
                                && matches!(
                                    initializer,
                                    E::PackageCall { .. } | E::DirectCall { .. }
                                ) =>
                        {
                            self.value(initializer, true)?;
                            live.insert(*id);
                        }
                        T::Option(t) if owned(t) && matches!(st, St::Let { .. }) => {
                            let E::TryValues { capacity } = initializer else {
                                return Err(unsupported("reservation operation"));
                            };
                            self.scalar(S::Usize)?;
                            self.expr(capacity)?;
                            pending = Some(*id)
                        }
                        T::Owner { .. } | T::Option(_) | T::Result(..) => {
                            return Err(unsupported("owner binding"))
                        }
                        _ => self.expr(initializer)?,
                    }
                }
                St::Return { value } => {
                    let transferred = match value {
                        E::Ok { operand }
                        | E::Err { operand }
                        | E::IntoValues { owner: operand } => operand.as_ref(),
                        other => other,
                    };
                    self.value(transferred, true)?;
                    if live
                        .iter()
                        .any(|slot| !matches!(transferred, E::Binding {id} if id == slot))
                    {
                        self.0.insert(CLEANUP);
                    }
                }
                St::Block { statements } | St::Loop { body: statements } => {
                    self.block(statements, &live, false)?
                }
                St::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    self.expr(condition)?;
                    self.block(then_branch, &live, false)?;
                    self.block(else_branch, &live, false)?;
                }
                St::Match {
                    scrutinee, arms, ..
                } => {
                    self.expr(scrutinee)?;
                    for arm in arms {
                        self.block(&arm.statements, &live, false)?;
                    }
                }
                St::While {
                    condition,
                    body,
                    measure,
                } => {
                    self.expr(condition)?;
                    self.expr(&measure.bound)?;
                    self.block(body, &live, false)?;
                }
                St::For { iterator, body, .. } => {
                    self.scalar(S::Usize)?;
                    self.expr(iterator)?;
                    self.block(body, &live, false)?;
                }
                St::Assign { place, value } => {
                    match place {
                        Place::Local { id } if live.contains(id) => {
                            return Err(unsupported("owner replacement"))
                        }
                        Place::Local { .. } => {}
                        Place::Element { base, index } => {
                            self.scalar(S::Usize)?;
                            self.expr(base)?;
                            self.expr(index)?;
                        }
                    }
                    self.expr(value)?;
                }
                St::Discard {
                    value:
                        value @ E::PackageCall {
                            signature:
                                Import::Specialized {
                                    result: T::Unit, ..
                                },
                            ..
                        },
                } => self.expr(value)?,
                St::Break | St::Continue => {}
                _ => return Err(unsupported("statement")),
            }
        }
        if pending.is_some() {
            return Err(unsupported("unconsumed reservation"));
        }
        if live != *inherited && !matches!(statements.last(), Some(St::Return { .. })) {
            return Err(unsupported("owner scope exit"));
        }
        Ok(())
    }
}
