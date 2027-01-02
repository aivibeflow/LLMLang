//! Closed scalar computations. A poll runs the entire child inline. The
//! same edge must carry the exact scalar signature, kind and contract at
//! every occurrence, regardless of duplicate pins in the graph index.
use super::*;
use crate::{
    canonical_ast::{
        AstEnvelope, BodyType, DirectCallSignature, Expression, ScalarCallSignature,
        ScalarCallableForm, ScalarCallableKind, Statement,
    },
    invalid,
    semantic_identity::SemanticFunction,
};

fn scalar_signature(mut signature: FunctionSignature) -> Result<ScalarCallSignature> {
    if signature.callable_kind() == CallableKind::Async {
        signature
            .typed
            .as_object_mut()
            .unwrap()
            .remove("callable_kind");
    }
    let typed = signature.into_scalar()?.typed;
    let parameters = typed["params"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| serde_json::from_value(p[1].clone()))
        .collect::<std::result::Result<_, _>>()?;
    Ok(ScalarCallSignature {
        parameters,
        result: serde_json::from_value(typed["result"].clone())?,
    })
}

impl Graph {
    fn computation_edge<'a>(
        &'a self,
        value: &Expression,
        awaited: bool,
        edges: &mut Vec<SchedulingBoundary<'a>>,
    ) -> Result<()> {
        use Expression::*;
        match value {
            DirectCall {
                reference,
                signature: DirectCallSignature::Scalar(expected),
                arguments,
            } => {
                let target = self
                    .get("functions", &[&reference.impl_hash])
                    .ok_or_else(|| invalid("unresolved computation edge"))?;
                let Row::UnifiedFunction(f) = &target.object().row else {
                    return Err(invalid("unclassified computation provider"));
                };
                let signature = self.pinned_signature(&f.function_signature_hash)?;
                if !f.arch.is_empty()
                    || !f.os.is_empty()
                    || f.provided_contract_hash != reference.required_contract_hash
                    || (signature.callable_kind() == CallableKind::Async) != awaited
                    || scalar_signature(signature)? != *expected
                {
                    return Err(invalid("computation edge requires exact portable signature, await kind and contract"));
                }
                for arg in arguments {
                    self.computation_edge(arg, false, edges)?;
                }
                edges.push(SchedulingBoundary::Inline(SchedulingCall::Exact(
                    &f.impl_hash,
                )));
            }
            Binding { .. } | I64 { .. } | Integer { .. } | Bool { .. } if !awaited => (),
            CheckedArithmetic { left, right, .. } | Compare { left, right, .. } if !awaited => {
                self.computation_edge(left, false, edges)?;
                self.computation_edge(right, false, edges)?;
            }
            _ => {
                return Err(invalid(
                    "unknown thread_block boundary in scalar computation",
                ))
            }
        }
        Ok(())
    }

    fn computation_calls<'a>(
        &'a self,
        f: &SemanticFunction,
    ) -> Result<(SchedulingEffectEvidence, Vec<SchedulingBoundary<'a>>)> {
        let signature = self.pinned_signature(&f.function_signature_hash)?;
        let asynchronous = signature.callable_kind() == CallableKind::Async;
        let expected = scalar_signature(signature)?;
        let envelope: AstEnvelope = serde_json::from_value(f.canonical_body.clone())
            .map_err(|_| invalid("unclassified thread_block in computation provider"))?;
        envelope.validate()?;
        let mut body = envelope.body;
        body.expand_counted_computation()?;
        if body.callable_form != ScalarCallableForm::Ordinary
            || body.callable_kind
                != if asynchronous {
                    ScalarCallableKind::Async
                } else {
                    ScalarCallableKind::Synchronous
                }
            || body.parameters
                != expected
                    .parameters
                    .into_iter()
                    .map(BodyType::Scalar)
                    .collect::<Vec<_>>()
            || body.result != BodyType::Scalar(expected.result)
        {
            return Err(invalid(
                "computation body disagrees with its exact signature",
            ));
        }
        let mut edges = vec![];
        let mut evidence = SchedulingEffectEvidence::from_masks(0, 0)?;
        self.computation_block(
            body.callable_kind,
            &body.statements,
            &mut edges,
            &mut evidence,
            &mut BTreeMap::new(),
        )?;
        Ok((evidence, edges))
    }

    // Canonical validation checks consumption per path. Binding IDs are
    // globally unique, so both arms can consult the same provenance map.
    fn computation_block<'a>(
        &'a self,
        kind: ScalarCallableKind,
        steps: &[Statement],
        edges: &mut Vec<SchedulingBoundary<'a>>,
        evidence: &mut SchedulingEffectEvidence,
        cold: &mut BTreeMap<u32, SchedulingCall<'a>>,
    ) -> Result<()> {
        for step in steps {
            let value = match step {
                Statement::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    let guard = match condition {
                        Expression::LogicalNot { operand } => operand.as_ref(),
                        other => other,
                    };
                    self.computation_edge(guard, false, edges)?;
                    self.computation_block(kind, then_branch, edges, evidence, cold)?;
                    self.computation_block(kind, else_branch, edges, evidence, cold)?;
                    continue;
                }
                // A checked scalar helper returns its error directly. This
                // exit adds no call or poll. Its guard and the caller's
                // propagation still belong to the ordinary outcome proof.
                Statement::Fail { .. } if kind == ScalarCallableKind::Synchronous => continue,
                Statement::Let { initializer, .. } => initializer,
                Statement::Return { value } => value,
                _ => return Err(invalid("unclassified computation statement")),
            };
            if let Statement::Let {
                id,
                ty: BodyType::Computation(_),
                ..
            } = step
            {
                if let Expression::Binding { id: source } = value {
                    let target = *cold
                        .get(source)
                        .ok_or_else(|| invalid("unknown moved future"))?;
                    cold.insert(*id, target);
                    continue;
                }
                // Arguments run at construction. Only the computation itself
                // is deferred. Polling that same instance activates it inline.
                self.computation_edge(value, true, edges)?;
                let Some(SchedulingBoundary::Inline(target)) = edges.pop() else {
                    return Err(invalid("missing cold target"));
                };
                edges.push(SchedulingBoundary::DeferredCold(target));
                cold.insert(*id, target);
            } else if let Expression::Await { operand } = value {
                if let Expression::Binding { id } = operand.as_ref() {
                    let target = *cold.get(id).ok_or_else(|| invalid("unavailable future"))?;
                    edges.push(SchedulingBoundary::Inline(target));
                } else {
                    self.computation_edge(operand, true, edges)?;
                }
                *evidence = SchedulingEffectEvidence::POTENTIAL_COROUTINE_WAIT;
            } else {
                self.computation_edge(value, false, edges)?;
            }
        }
        Ok(())
    }

    pub(in crate::graph) fn check_computations(&self) -> Result<()> {
        self.computation_scheduling().map(drop)
    }

    /// Replay the exact checked scalar graph for source diagnostics. Do not
    /// infer activated edges from deduplicated proof obligations.
    pub fn computation_scheduling(&self) -> Result<
        BTreeMap<&str, (SchedulingEffectEvidence, Vec<SchedulingBoundary<'_>>)>,
    > {
        let mut roots = BTreeSet::new();
        for object in &self.objects {
            let Row::UnifiedFunction(f) = &object.row else {
                continue;
            };
            let mut signature = self.pinned_signature(&f.function_signature_hash)?;
            if f.canonical_body["body"]["kind"] == crate::canonical_ast::hosted::KIND {
                crate::canonical_ast::hosted::check(&f.canonical_body)?;
                continue;
            }
            if matches!(f.canonical_body["body"]["kind"].as_str(), Some(crate::primitive::HOSTED | crate::primitive::SOURCE)) {
                crate::primitive::check_typed_wrapper(&f.canonical_body)?;
                continue;
            }
            signature.check_unified_computation_signature()?;
            let kind = signature.callable_kind();
            if kind == CallableKind::Async {
                roots.insert(f.impl_hash.as_str());
            } else if kind == CallableKind::Suspending {
                let tail: AstEnvelope = serde_json::from_value(f.canonical_body.clone())?;
                tail.validate()?;
                // Only the ordinary item 102 package projection may carry
                // this qualifier. Check both prototypes again at recovery.
                if !tail.scalar_package_tail() || signature.is_movable_fiber() {
                    return Err(invalid("unsupported suspension or callable kind mismatch"));
                }
                signature.typed.as_object_mut().unwrap().remove("callable_kind");
                let expected = scalar_signature(signature)?;
                let [Statement::Return { value: Expression::PackageCall {
                    reference, signature: crate::canonical_ast::PackageCallSignature::Scalar(callee), ..
                }}] = tail.body.statements.as_slice() else {
                    return Err(invalid("missing qualified scalar tail"));
                };
                let provider = self.pinned_signature(&reference.function_signature_hash)?;
                if tail.body.result != BodyType::Scalar(expected.result)
                    || tail.body.parameters != expected.parameters.into_iter().map(BodyType::Scalar).collect::<Vec<_>>()
                    || provider.callable_kind() != CallableKind::Synchronous
                    || scalar_signature(provider)? != *callee
                {
                    return Err(invalid("incompatible qualified scalar tail"));
                }
            } else if f.canonical_body["body"].get("callable_kind").is_some() {
                return Err(invalid("unsupported suspension or callable kind mismatch"));
            }
        }
        if roots.is_empty() {
            return Ok(BTreeMap::new());
        }
        // This projection has no representation for a cold value escaping
        // into a synchronous body. Check actual AST pins, never obligation
        // links, even on recovery of a caller outside the async closure.
        for (index, calls) in self.call_references.iter().enumerate() {
            let Row::UnifiedFunction(caller) = &self.objects[index].row else {
                continue;
            };
            if !roots.contains(caller.impl_hash.as_str()) && calls.iter().any(|(callee,_)| {
                matches!(&self.objects[*callee].row,Row::UnifiedFunction(f) if roots.contains(f.impl_hash.as_str()))
            }) {
                return Err(invalid("cold computation requires an explicit async await"));
            }
        }
        let mut graph = BTreeMap::new();
        let mut pending: Vec<_> = roots.iter().copied().collect();
        while let Some(id) = pending.pop() {
            if graph.contains_key(id) {
                continue;
            }
            let Some(Row::UnifiedFunction(f)) =
                self.get("functions", &[id]).map(|n| &n.object().row)
            else {
                return Err(invalid("missing computation provider"));
            };
            let (facts, edges) = self.computation_calls(f)?;
            for edge in &edges {
                if let SchedulingBoundary::Inline(SchedulingCall::Exact(child)) = edge {
                    pending.push(*child);
                }
            }
            graph.insert(id, (facts, edges));
        }
        let nodes = graph
            .iter()
            .map(|(&id, (local, edges))| {
                (
                    id,
                    SchedulingNode {
                        local_evidence: *local,
                        boundaries: edges,
                    },
                )
            })
            .collect();
        const THREAD_BLOCK: u32 = 1 << 4;
        for root in roots {
            if let Some(reason) = check_scheduling_exclusions(root, &nodes, THREAD_BLOCK)? {
                return Err(invalid(format!(
                    "coroutine must exclude thread_block: {reason:?}"
                )));
            }
        }
        Ok(graph)
    }
}
