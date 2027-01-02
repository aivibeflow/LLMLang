//! Finite observations for a typed lookup VC. Never grants admission.
use super::{
    callable_source, native,
    sequence_proof::{typed_index, MAX_SOURCE_BYTES},
    Package,
};
use llmlang_spg::canonical_ast::{
    CheckedArithmetic as A, Comparison as C, ConversionMode, Expression as E, ScalarBody,
    ScalarType as T, Statement as S,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::spanned::Spanned;

pub(super) mod domain;
pub(super) const MAX_LENGTH: u64 = 8;

struct Run {
    locals: BTreeMap<u32, (T, i128)>,
    length: i128,
    byte: u8,
    slot: Option<i128>,
}

impl Run {
    fn new(length: i128, request: i128, byte: u8) -> Self {
        Self {
            locals: BTreeMap::from([(1, (T::I64, request))]),
            length,
            byte,
            slot: None,
        }
    }

    // The VC generator validates both typed trees first. One observation
    // per tree suffices only for a single immutable read at the same slot.
    fn expr(&mut self, e: &E) -> Option<(T, i128)> {
        let (ty, value) = match e {
            E::Binding { id } => *self.locals.get(id)?,
            E::I64 { value } => (T::I64, i128::from(*value)),
            E::Integer { ty, value } => (*ty, value.parse().ok()?),
            E::SliceLen { operand } if matches!(**operand, E::Binding { id: 0 }) => {
                (T::Usize, self.length)
            }
            E::IntegerConversion {
                mode: ConversionMode::Proof,
                target,
                operand,
                ..
            } => (*target, self.expr(operand)?.1),
            E::CheckedArithmetic {
                operator,
                left,
                right,
            } => {
                let (ty, a) = self.expr(left)?;
                let b = self.expr(right)?.1;
                (
                    ty,
                    match operator {
                        A::Add => a.checked_add(b)?,
                        A::Subtract => a.checked_sub(b)?,
                        A::Multiply => a.checked_mul(b)?,
                        _ => return None,
                    },
                )
            }
            E::Compare {
                operator,
                left,
                right,
            } => {
                let a = self.expr(left)?.1;
                let b = self.expr(right)?.1;
                (
                    T::Bool,
                    i128::from(match operator {
                        C::Equal => a == b,
                        C::NotEqual => a != b,
                        C::Less => a < b,
                        C::LessOrEqual => a <= b,
                        C::Greater => a > b,
                        C::GreaterOrEqual => a >= b,
                    }),
                )
            }
            E::LogicalAnd { left, right } => (
                T::Bool,
                i128::from(self.expr(left)?.1 != 0 && self.expr(right)?.1 != 0),
            ),
            E::LogicalOr { left, right } => (
                T::Bool,
                i128::from(self.expr(left)?.1 != 0 || self.expr(right)?.1 != 0),
            ),
            E::Index { base, index } if matches!(**base, E::Binding { id: 0 }) => {
                let k = self.expr(index)?.1;
                if !(0..self.length).contains(&k) || self.slot.replace(k).is_some() {
                    return None;
                }
                (T::U8, self.byte.into())
            }
            _ => return None,
        };
        (ty == T::Bool || ty.integer_contains(value)).then_some((ty, value))
    }

    fn block(&mut self, statements: &[S]) -> Option<Option<i128>> {
        for stmt in statements {
            match stmt {
                S::Let {
                    id, initializer, ..
                } => {
                    let value = self.expr(initializer)?;
                    self.locals.insert(*id, value);
                }
                S::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    let branch = if self.expr(condition)?.1 != 0 {
                        then_branch
                    } else {
                        else_branch
                    };
                    if let Some(result) = self.block(branch)? {
                        return Some(Some(result));
                    }
                }
                S::Return { value } => return Some(Some(self.expr(value)?.1)),
                _ => return None,
            }
        }
        Some(None)
    }
}

#[derive(Clone, Copy)]
enum Origin {
    Local(u32),
    Inline,
}

// Prefer the earliest computed local identified by the VCG. If the slot
// was computed at the load itself, require one unambiguous body load site.
// Source spans are used only for display, never to establish the slot value.
fn origin<'a>(body: &ScalarBody, vc: &[Value], source: &'a str) -> Option<(Origin, &'a str)> {
    let mut syntax = syn::parse_str::<syn::Block>(source).ok()?;
    if syntax.stmts.len() != body.statements.len() {
        return None;
    }
    let mut sites = vc.iter().filter(|s| s["kind"] == "pre_redirect");
    let Some(first) = sites.next() else {
        use syn::visit_mut::VisitMut;
        let mut loads = vc.iter().filter(|s| s["kind"] == "pre_load"
            && s["path"].as_str().is_some_and(|p| p.starts_with("/body/statements/")));
        let path = &loads.next()?["path"];
        if loads.any(|site| site["path"] != *path) { return None; }

        struct Subscripts(Vec<std::ops::Range<usize>>);
        impl VisitMut for Subscripts {
            fn visit_expr_index_mut(&mut self, index: &mut syn::ExprIndex) {
                self.0.push(index.index.span().byte_range());
                syn::visit_mut::visit_expr_index_mut(self, index);
            }
        }
        let mut spans = Subscripts(Vec::new());
        spans.visit_block_mut(&mut syntax);
        let [span] = spans.0.as_slice() else { return None };
        return Some((Origin::Inline, source.get(span.clone())?));
    };
    let path = first["path"].as_str()?;
    if sites.any(|s| s["path"] != path) {
        return None;
    }
    let pos = path
        .strip_prefix("/body/statements/")?
        .strip_suffix("/initializer")?
        .parse::<usize>()
        .ok()?;
    let S::Let { id, .. } = body.statements.get(pos)? else {
        return None;
    };
    let syn::Stmt::Local(local) = syntax.stmts.get(pos)? else {
        return None;
    };
    Some((
        Origin::Local(*id),
        source.get(local.init.as_ref()?.expr.span().byte_range())?,
    ))
}

fn observe(body: &ScalarBody, expected: &E, origin: Origin, len: i128, i: i128) -> Option<Value> {
    let mut first = None;
    let mut correct = true;
    for byte in 0..=u8::MAX {
        let mut run = Run::new(len, i, byte);
        let mut spec = Run::new(len, i, byte);
        let actual = run.block(&body.statements)??;
        let wanted = spec.expr(expected)?.1;
        let index = i64::try_from(match origin {
            Origin::Local(id) => run.locals.get(&id)?.1,
            // Run::expr checks the computed value before recording the load.
            // Exiting without evaluating an inline index supplies no evidence.
            Origin::Inline => run.slot?,
        }).ok()?;
        if spec.slot != Some(i) || run.slot.is_some_and(|k| k != i128::from(index)) {
            return None;
        }
        let initial = first.get_or_insert((index, run.slot, actual, wanted));
        if (index, run.slot) != (initial.0, initial.1) {
            return None;
        }
        correct &= run.slot == Some(i) && actual == wanted;
    }
    let (index, slot, base, requested) = first?;
    Some(json!({
        "length":len,"requested":i,"computed":index,"bounds":(0..len).contains(&i128::from(index)),
        "loaded_slot":slot,"result_base":base,"requested_base":requested,"selection":correct,
    }))
}

pub(super) fn check(
    package: &Package,
    hash: &str,
    role: &Value,
    rules: &[&Value],
    catalog: Option<&native::Catalog>,
) -> Option<Value> {
    let row = &package.tables["functions"][hash];
    if role["kind"] != "body_conformance"
        || role["contract_hash"] != row["provided_contract_hash"]
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || llmlang_spg::is_c_import(row)
        || !native::slice_len_is_intrinsic(&package.manifest.language_version, catalog?)
    {
        return None;
    }
    let signature = package.function_signature(row).ok()?;
    let sig = &signature.typed;
    let [slice, request] = sig["parameters"].as_array()?.as_slice() else {
        return None;
    };
    if slice["type"] != "ByteSlice"
        || request["type"] != "I64"
        || sig["result"] != "I64"
        || ["safety", "callable_kind", "type_parameters"]
            .iter()
            .any(|k| sig.get(*k).is_some())
    {
        return None;
    }
    let (cap, pins, predicate) = domain::derive(rules, slice["name"].as_str()?, request["name"].as_str()?)?;
    let source = row["canonical_body"].as_str()?;
    if source.len() > MAX_SOURCE_BYTES
        || predicate.len() > MAX_SOURCE_BYTES
        || rules
            .iter()
            .any(|r| r["contract_hash"] != role["contract_hash"])
    {
        return None;
    }
    let (body, expected) =
        callable_source::project_lookup(package, catalog?, signature, source, predicate).ok()?;
    let vc = typed_index::conditional_sites(&body, cap, &expected).ok()?;
    let (site, expression) = origin(&body, &vc, source)?;
    let mut cases = Vec::new();
    for len in 1..=i128::from(cap) {
        for i in 0..len {
            cases.push(observe(&body, &expected, site, len, i)?);
        }
    }
    Some(json!({
        "model":"bounded-signed-byte-index/v1", "admitting":false,
        "implementation_hash":hash, "contract_hash":role["contract_hash"],
        "rules":pins, "cap":cap, "expression":expression,
        "bounds":{"id":"computed_in_range","stage":"before_redirect",
                  "holds":cases.iter().all(|r| r["bounds"] == true)},
        "selection":{"id":"requested_byte_and_packed_result","requires":["computed_in_range"],
                     "holds":cases.iter().all(|r| r["selection"] == true)},
        "cases":cases,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(source: &str) -> Option<Value> {
        let package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        });
        let sig = llmlang_spg::parse_function_signature(
            &package.manifest,
            "(data: ByteSlice, pos: I64) -> I64",
        )
        .unwrap();
        let (body, expected) = callable_source::project_lookup(
            &package, &native::Catalog::new(), sig, source, "result == (data[pos] as I64) + 7",
        ).unwrap();
        let vc = typed_index::conditional_sites(&body, 3, &expected).unwrap();
        let (id, expr) = origin(&body, &vc, source).unwrap();
        assert!(source.contains(&format!("let offset = {expr};")));
        observe(&body, &expected, id, 3, 2)
    }

    #[test]
    fn follows_actual_returns_and_checks_the_last_byte() {
        let source = "{
            let offset = pos * 1;
            if offset >= (slice::len(data) as I64) { return -4; }
            let octet = data[offset as Usize];
            if (octet as I64) == 255 { return 262; }
            return 7 + (octet as I64);
        }";
        let row = sample(source).unwrap();
        assert_eq!(row["selection"], true);
        assert_eq!(row["result_base"], 7);
        assert_eq!(row["loaded_slot"], 2);
        let expanded = source.replace("pos * 1", &format!("pos{}", " + 0".repeat(29)));
        // Match the server worker stack for deeply nested source projection.
        let expanded_row = std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(move || sample(&expanded))
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(expanded_row.unwrap(), row);
        let changed = sample(&source.replace("262", "261")).unwrap();
        assert_eq!(changed["selection"], false);
        assert!(sample(&source.replace("262", "9223372036854775807 + 1")).is_none());
        assert!(sample(&source.replace("262", "data[pos as Usize] as I64")).is_none());
    }
}
