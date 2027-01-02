//! Direct ADR-076 summaries for synchronous byte bodies. This is deliberately
//! separate from the proof, provider, lowering and eligibility machinery.
use super::*;
use llmlang_spg::canonical_ast::{
    self as ast, ordinary_launcher, ordinary_project_helper, ordinary_run_frame, BodyType as T,
    DirectCallSignature as Direct, Expression as E, OwnerBorrow, PackageCallSignature as Import,
    Pattern, Place, ScalarType as S, Statement as St, WordType,
};

const WIDTH: &str = "lang.type.u64";
const CLEANUP: &str = "lang.cleanup";

pub(super) fn covers(row: &Value) -> bool {
    let b = &row["canonical_body"]["body"];
    match b["kind"].as_str() {
        Some(
            ordinary_launcher::KIND | ordinary_project_helper::KIND | ordinary_run_frame::KIND,
        ) => true,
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
    let b = &value["body"];
    // Closed aggregate operations have their own canonical decoders. Check
    // their entire payload and declaration before using any operation facts.
    if let Some(kind) = b["kind"].as_str() {
        let signature = match kind {
            ordinary_launcher::KIND => ordinary_launcher::SIGNATURE,
            ordinary_project_helper::KIND => ordinary_project_helper::SIGNATURE,
            ordinary_run_frame::KIND => ordinary_run_frame::SIGNATURE,
            _ => return Err(unsupported("aggregate operation")),
        };
        llmlang_spg::resolve_function_signature(
            &package.manifest,
            row["function_signature_hash"]
                .as_str()
                .ok_or_else(|| unsupported("signature"))?,
            signature,
        )
        .map_err(validation)?;
        ast::encode_body(value).map_err(validation)?;
        // Both the receive cursor and the bounded reservation preflight
        // use USize. File sinks and the local scratch allocation are owned.
        // The launch limit is a USize bound, not a signed arithmetic node.
        if b["receive"].is_object() || b["preflight"].is_object() {
            flags.insert(WIDTH);
        } else {
            return Err(unsupported("dispatch bounds"));
        }
        if b["file_sinks"].is_array()
            || b["send"]["file_sinks"].is_array()
            || b["scratch"].is_object()
        {
            flags.insert(CLEANUP);
        } else {
            return Err(unsupported("dispatch owner exits"));
        }
        return Ok(());
    }
    let envelope: ast::AstEnvelope = serde_json::from_value(value.clone()).map_err(validation)?;
    envelope.validate().map_err(validation)?;
    walk_body(&decl, envelope.body, flags, calls)
}

/// Derive one direct summary only in the independently resolved member.
/// The selected codec reconstructs the canonical body and validates the
/// source borrows before the shared byte walk. A raw row cannot supply pins.
/// Keep this separate from the context-free persisted function index.
pub(crate) fn dispatch_projection(
    original: &Package,
    selected: &llmlang_spg::hosted_vector::SelectedDispatch,
    candidate: &Value,
) -> Result<(llmlang_spg::capabilities::Summary, SourceCalls)> {
    let root = selected.function();
    let selection = selected.selection();
    let version = selection["publication"].as_str().ok_or_else(|| unsupported("origin version"))?;
    let versions = original.tables.get("versions").ok_or_else(|| unsupported("origin versions"))?;
    if !original.is_unified_profile() || !llmlang_spg::unified_table_layout(&original.tables)
        || versions.len() != 1
        || versions.get(version).is_none_or(|v| v["version_hash"] != version)
        || candidate != &root.to_selected_row(selected).map_err(validation)?
        || !covers(candidate) {
        return Err(unsupported("selected row or origin version"));
    }
    let pin = selected.selection()["original"]
        .as_str()
        .ok_or_else(|| unsupported("origin"))?;
    let row = original.tables["functions"]
        .get(pin)
        .ok_or_else(|| unsupported("origin"))?;
    let decl = original.function_signature(row).map_err(validation)?;
    llmlang_spg::semantic_identity::SemanticFunction::from_row(pin, row).map_err(validation)?;
    if row["impl_hash"] != pin
        || row["function_signature_hash"] != root.function_signature_hash
        || row["provided_contract_hash"] != root.provided_contract_hash
        || decl.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || llmlang_spg::function_signature_text(&decl.typed).map_err(validation)?
            != llmlang_spg::named_function_text::ROW_PROJECTOR_SIGNATURE
    {
        return Err(unsupported("scoped declaration"));
    }
    let envelope: ast::AstEnvelope = serde_json::from_value(root.canonical_body.clone())?;
    let mut calls = SourceCalls::default();
    let mut flags = BTreeSet::new();
    walk_body(&decl, envelope.body, &mut flags, Some(&mut calls))?;
    let direct = flags.into_iter().map(str::to_owned).collect::<Vec<_>>();
    llmlang_spg::capabilities::validate(&direct).map_err(validation)?;
    // The selection includes member, full provider provenance, ordered
    // references and scoped record. No proof attempt or caller feature input.
    let analysis_context_digest = hash(&(
        "adr-076/direct-selected-byte-body/v1", context(candidate), env!("CARGO_PKG_VERSION"),
        &original.manifest.language_version, &original.manifest.language_component_registry_digest,
        llmlang_spg::capabilities::NAMES, selection,
    ))?;
    Ok((llmlang_spg::capabilities::Summary {
        impl_hash: root.impl_hash.clone(),
        analysis_context_digest,
        status: "complete".into(),
        direct_features: Some(direct),
        diagnostics: Vec::new(),
    }, calls))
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

#[cfg(test)]
mod tests {
    use super::*;

    // Independently reviewed authored operations. In particular, generated
    // text mentions I64 in several emitters. Only one does signed arithmetic.
    // A returned owner moves. A live output abandoned by an early return or
    // a temporary vector left behind on success requires cleanup.
    #[test]
    fn maintained_byte_features() -> Result<()> {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        let dir = "bootstrap_rust_compiller";
        let (mut program, _) = Server::load_snapshot(&base.join(dir))?;
        let index = program.feature_index()?;
        let by_name = program.tables["bindings"]
            .values()
            .map(|binding| {
                let interface = binding["interface_hash"].as_str().unwrap();
                let name = program.tables["interfaces"][interface]["name"]
                    .as_str()
                    .unwrap();
                (
                    name.rsplit('.').next().unwrap().to_owned(),
                    binding["impl_hash"].as_str().unwrap().to_owned(),
                )
            })
            .collect::<BTreeMap<_, _>>();
        assert_eq!(by_name.len(), 35);
        assert_eq!(index.rows().len(), by_name.len());
        for (name, id) in &by_name {
            let row = index.rows().values().find(|r| &r.impl_hash == id).unwrap();
            let expected = match name.as_str() {
                "capacity" | "stride" | "layout" | "convert_reserved_output" => vec![],
                "emit_read" => vec!["lang.type.i64", "lang.type.u64"],
                "authenticated_source"
                | "command_leaf"
                | "command_multi"
                | "emit_join"
                | "emit_validator"
                | "guard_rewrite"
                | "rewrite_renderer"
                | "render_reserved"
                | "main"
                | "project_helper"
                | "run_frame" => vec!["lang.cleanup", "lang.type.u64"],
                "binary" | "call_operands" | "command_dispatch" | "command_full"
                | "emit_offset" | "field_end" | "guard_dispatch" | "operand_guard"
                | "operator" | "project_call" | "quoted_pin" | "read_decimal"
                | "reserve_output" | "rewrite_launcher" | "rewrite_prefix"
                | "row_projector" | "scan" | "signed_read" | "validator" => {
                    vec!["lang.type.u64"]
                }
                _ => panic!("unreviewed member {name}"),
            };
            assert_eq!(row.status, "complete", "{dir}/{name} {:?}", row.diagnostics);
            assert_eq!(
                row.direct_features.as_ref().unwrap(),
                &expected,
                "{dir}/{name}"
            );
        }

        // Negative controls only exercise the in-memory projection. No
        // modified row is imported or presented as a valid publication.
        let frame = &by_name["run_frame"];
        program
            .tables
            .get_mut("functions")
            .unwrap()
            .get_mut(frame)
            .unwrap()["canonical_body"]["body"]["dispatch"]["result"] = json!("unknown");
        let layout = &by_name["layout"];
        let body = &mut program
            .tables
            .get_mut("functions")
            .unwrap()
            .get_mut(layout)
            .unwrap()["canonical_body"];
        let mut envelope: ast::AstEnvelope = serde_json::from_value(body.clone())?;
        envelope.body.statements.insert(
            0,
            St::Discard {
                value: E::U128 { value: "1".into() },
            },
        );
        envelope.validate().map_err(validation)?;
        *body = serde_json::to_value(envelope)?;
        let refused = super::super::projection(&program, &[frame.clone(), layout.clone()])?;
        assert_eq!(refused.len(), 2);
        for row in refused {
            assert_eq!(row.status, "incomplete");
            let reason = if row.impl_hash == *layout {
                "unclassified byte body statement"
            } else {
                "noncanonical typed ordinary frame"
            };
            assert!(
                row.diagnostics.iter().any(|d| d.contains(reason)),
                "{:?}",
                row.diagnostics
            );
            assert!(row.direct_features.is_none());
            assert!(!row.diagnostics.is_empty());
        }
        Ok(())
    }
}
