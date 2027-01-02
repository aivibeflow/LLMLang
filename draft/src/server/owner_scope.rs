//! Finite lexical release for noncopyable local records. The producer reads
//! exact record literals and follows whole-local moves, including shadowing.
//! Replay independently resolves bindings in the closed source grammar.
//! The enclosing proof still requires the original bounded contract, record
//! schema and exclusive disposer. Only one block-result transfer is modeled
//! per early exit. It remains a counterexample to release in the inner scope.
//! Partial moves, nested component cleanup and arbitrary provider effects
//! require separate evidence and are outside this checker.
use super::{native, proof_receipts::digest, sequence_proof, Package, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;

// Named observations in the lexical-owner/1 retirement predicate. They do
// not prescribe storage offsets, declaration order or constructor order.
const OBSERVATIONS: [&str; 3] = ["tag", "live", "keep"];

// The bounded retirement rule requires a single write of the original
// retention flag to the live flag. Independently trace its operand backwards
// over the canonical statements, including shadowed bindings.
fn release_transition(source: &str, fields: &[llmlang_spg::structure::Field]) -> Option<()> {
    use llmlang_spg::canonical_ast::verification_ir::field_copy;
    if source.len() > 4096 || !source.bytes().all(|b| b.is_ascii_alphanumeric() || b" _;:{}=.".contains(&b))
        || source.matches('{').count() != 1
    {
        return None;
    }
    let block = syn::parse_str(source).ok()?;
    let effect = field_copy::project(&block, "self", fields)?;
    let target = fields.get(effect.destination)?.name.as_str();
    let origin = fields.get(effect.source)?.name.as_str();
    let [_, before, after] = OBSERVATIONS;
    if target != before || origin != after {
        return None;
    }

    let body = source.trim().strip_prefix('{')?.strip_suffix('}')?.trim().strip_suffix(';')?;
    let mut statements = body.rsplit(';').map(str::trim);
    let (place, value) = statements.next()?.split_once('=')?;
    let member = |text: &str| text.split_once('.').is_some_and(|(base, name)|
        base.trim() == "self" && fields.iter().any(|field| field.name == name.trim()));
    if !member(place) || place.split_once('.')?.1.trim() != target {
        return None;
    }
    let mut selected = value.trim();
    let mut unresolved = std::collections::BTreeSet::new();
    if !member(selected) { unresolved.insert(selected); }
    for statement in statements {
        let (binding, rhs) = statement.strip_prefix("let ")?.split_once('=')?;
        let (binding, rhs) = (binding.trim(), rhs.trim());
        llmlang_spg::canonical_ast::binding_ident(binding)?;
        unresolved.remove(binding);
        if !member(rhs) { unresolved.insert(rhs); }
        if selected == binding { selected = rhs; }
    }
    (unresolved.is_empty() && member(selected) && selected.split_once('.')?.1.trim() == origin).then_some(())
}

// The subject already binds the signature hash. Resolve its parameter names
// from that same pin at planning and admission, never from a proof row.
struct Subject {
    wire: Value,
    names: [String; 2],
}

fn unique<T>(mut rows: impl Iterator<Item = T>) -> Option<T> {
    let row = rows.next()?;
    rows.next().is_none().then_some(row)
}

fn subject(package: &Package, root: &str, record: &str) -> Option<Subject> {
    let t = &package.tables;
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || !package.manifest.dependencies.is_empty()
        || t["versions"].len() != 1
    {
        return None;
    }
    let row = t["structures"].get(record)?;
    let declaration = &row["canonical_declaration"];
    let typed = super::native_record::declaration(package, record).ok()?;
    let cleanup = super::native_record::cleanup_interface(&typed).ok()?;
    let name = typed.name.as_str();
    let owner = name.rsplit_once('.')?.0;
    if !typed.parents.is_empty() || typed.contract_hash.is_some() || typed.resource.is_some()
        || typed.variants.is_some() || serde_json::to_value(&typed).ok()? != *declaration
        || typed.fields.len() != OBSERVATIONS.len()
        || !OBSERVATIONS.iter().all(|key| typed.fields.iter().any(|field| {
            field.name == *key && matches!(&field.kind, llmlang_spg::structure::MemberType::Scalar(t) if t == "I64")
        }))
    {
        return None;
    }
    let link = unique(t["structure_bindings"].values().filter(|b| b["name"] == name))?;
    if link["struct_impl_hash"] != record {
        return None;
    }
    let mut interfaces = std::collections::BTreeSet::new();
    let drop = unique(t["bindings"].values().filter(|b| {
        b["interface_hash"].as_str().and_then(|id| t["interfaces"].get(id))
            .is_some_and(|api| api["name"] == cleanup)
    }))?;
    if drop["impl_hash"] == root {
        return None;
    }
    let exports = t["bindings"].values().filter(|b| b["impl_hash"] == root);
    for binding in exports.chain(std::iter::once(drop)) {
        let f = t["functions"].get(binding["impl_hash"].as_str()?)?;
        let id = binding["interface_hash"].as_str()?;
        let i = t["interfaces"].get(id)?;
        if binding["impl_hash"] == root
            && (!i["name"].as_str()?.starts_with(&format!("{owner}.")) || !interfaces.insert(id))
        {
            return None;
        }
        if binding["version_hash"] != link["version_hash"]
            || llmlang_spg::is_c_import(f)
            || ["arch", "os"]
                .iter()
                .any(|k| f[*k] != "" || binding[*k] != "")
            || i["public_contract_hash"] != f["provided_contract_hash"]
        {
            return None;
        }
    }
    let f = &t["functions"][root];
    let disposer = t["functions"].get(drop["impl_hash"].as_str()?)?;
    let signature = package.function_signature(f).ok()?.typed;
    let [count, failure] = super::changes::required_contract::parameters(&signature).ok()?;
    let cleanup_signature = package.function_signature(disposer).ok()?.typed;
    let [receiver] = cleanup_signature["parameters"].as_array()?.as_slice() else { return None };
    if signature.as_object()?.len() != 2
        || signature["result"] != "I64"
        || signature["parameters"].as_array()?.iter().any(|p| p["type"] != "I64")
        || [count, failure].contains(&"result")
        || cleanup_signature.as_object()?.len() != 3
        || cleanup_signature["safety"] != "safe"
        || cleanup_signature["result"] != "Unit"
        || receiver["name"] != "self"
        || llmlang_spg::structure::receiver_type(&receiver["type"])
            != Some((record, llmlang_spg::structure::ReceiverMode::Exclusive))
        || t["interfaces"][drop["interface_hash"].as_str()?]["name"] != cleanup
        || f["provided_contract_hash"] == disposer["provided_contract_hash"]
    {
        return None;
    }
    release_transition(disposer["canonical_body"].as_str()?, &typed.fields)?;
    let rules = &t["contract_rules"];
    if rules.values().any(|r| r["contract_hash"] == disposer["provided_contract_hash"]) {
        return None;
    }
    let projection = crate::contract_frontend::integer_domain::projection(
        [count, failure],
        rules.values().filter(|r| r["contract_hash"] == f["provided_contract_hash"]),
    )?;
    // The postcondition identifies the projected flag, even when both
    // inputs have the same domain. Preserve signature order in the pins.
    let (count, failure, ranges) = match projection.result_slot {
        1 => (count, failure, projection.ranges),
        0 => (failure, count, [projection.ranges[1], projection.ranges[0]]),
        _ => return None,
    };
    let [(0, cap @ 1..=3), (0, 1)] = ranges else { return None };
    let mut pins = projection.premises;
    pins.push(projection.conclusion);
    // Keep the original single-export receipt byte-stable. For aliases,
    // bind the entire sorted roster independently of SPG traversal order.
    let first = interfaces.pop_first()?;
    let mut wire = json!({"model":"lexical-owner/1","manifest":package.manifest,"cap":cap,"rules":pins,
        "record":record,"version":link["version_hash"],"implementation":root,"interface":first,
        "contract":f["provided_contract_hash"],"signature":f["function_signature_hash"],"body":f["canonical_body"],
        "dispose":drop["impl_hash"],"dispose_api":drop["interface_hash"],"dispose_body":disposer["canonical_body"],
        "dispose_signature":disposer["function_signature_hash"],"dispose_contract":disposer["provided_contract_hash"]});
    if !interfaces.is_empty() {
        wire["aliases"] = json!(interfaces);
    }
    Some(Subject { wire, names: [count.to_owned(), failure.to_owned()] })
}

// Each binding has its own drop position. A move consumes the source
// slot and rebinds its exact record and acquisition at the new position.
// Retain empty slots so a moved binding cannot resolve to an older shadow.
#[derive(Default)]
struct Locals {
    slots: Vec<(syn::Ident, Option<usize>)>,
    records: Vec<String>,
}

impl Locals {
    fn take(&mut self, name: &syn::Ident) -> Option<usize> {
        self.slots
            .iter_mut()
            .rev()
            .find(|(id, _)| id == name)?
            .1
            .take()
    }

    fn bind(&mut self, local: &syn::Local) -> Option<usize> {
        let syn::Pat::Ident(binding) = &local.pat else {
            return None;
        };
        let init = local.init.as_ref()?;
        if binding.by_ref.is_some() || binding.subpat.is_some() || init.diverge.is_some() {
            return None;
        }
        let origin = match init.expr.as_ref() {
            syn::Expr::Path(path) if path.qself.is_none() => self.take(path.path.get_ident()?)?,
            value => {
                self.records
                    .push(super::native_record::exact_record_literal(value)?);
                self.records.len() - 1
            }
        };
        self.slots.push((binding.ident.clone(), Some(origin)));
        Some(origin)
    }

    fn unwind(self) -> impl Iterator<Item = usize> {
        self.slots.into_iter().rev().filter_map(|(_, slot)| slot)
    }
}

fn bounded_source(q: &Value) -> Option<&str> {
    let source = q["body"].as_str()?;
    if source.len() > 4096
        || !source
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" _;:{},=&-".contains(&b))
        || source.matches('{').count() > 24
    {
        return None;
    }
    Some(source)
}

fn signed_literal(expr: &syn::Expr) -> Option<i64> {
    let (literal, negative) = match expr {
        syn::Expr::Unary(op) if matches!(op.op, syn::UnOp::Neg(_)) => (&*op.expr, true),
        _ => (expr, false),
    };
    let syn::Expr::Lit(lit) = literal else { return None };
    let syn::Lit::Int(n) = &lit.lit else { return None };
    if n.suffix() != "i64" { return None; }
    let magnitude = n.base10_parse::<i128>().ok()?;
    i64::try_from(if negative { -magnitude } else { magnitude }).ok()
}

// Evaluate a pure return operand at the guard's unique valuation.
// Never recover a shadowed argument, even when its replacement moved.
fn returned(
    stmt: &syn::Stmt, inputs: [&str; 2], point: [u64; 2], locals: &Locals,
) -> Option<u64> {
    use syn::{Expr, Stmt};
    let Stmt::Expr(Expr::Return(ret), Some(_)) = stmt else { return None };
    match ret.expr.as_deref()? {
        Expr::Lit(expr) => {
            let syn::Lit::Int(n) = &expr.lit else { return None };
            (n.suffix() == "i64").then_some(n.base10_parse::<u64>().ok()?)
        }
        Expr::Path(path) => {
            let id = path.path.get_ident()?;
            if locals.slots.iter().any(|(bound, _)| bound == id) {
                return None;
            }
            Some(point[inputs.iter().position(|name| id == *name)?])
        }
        _ => None,
    }
}

// Derive the initialized stack and unwind it on each syntactic edge.
// Neither a release count nor the last return value can certify ownership.
fn produce_for(q: &Value, [count, failure]: [&str; 2]) -> Option<Value> {
    use syn::{Expr, Stmt};
    let source = bounded_source(q)?;
    let block: syn::Block = syn::parse_str(source).ok()?;
    let cap = q["cap"].as_u64().filter(|n| (1..=3).contains(n))?;
    let mut rows = std::collections::BTreeMap::new();
    let (last, branches) = block.stmts.split_last()?;
    for stmt in branches {
        let Stmt::Expr(Expr::If(branch), None) = stmt else {
            return None;
        };
        let point = llmlang_spg::canonical_ast::verification_ir::terms::finite::point(
            &branch.cond, [(count, cap), (failure, 1)],
        )?;
        if branch.else_branch.is_some() || rows.contains_key(&point) {
            return None;
        }
        let mut frame = Locals::default();
        let mut values = Vec::new();
        let statements = branch.then_branch.stmts.as_slice();
        let fallback = returned(last, [count, failure], point, &frame)?;
        let early = matches!(statements.last(), Some(Stmt::Expr(Expr::Return(_), Some(_))));
        let mut transfer = None;
        let locals = match statements {
            [Stmt::Local(held), Stmt::Expr(Expr::Return(_), Some(_))]
                if matches!(&*held.init.as_ref()?.expr, Expr::Block(_)) =>
            {
                let Expr::Block(inner) = &*held.init.as_ref()?.expr else {
                    return None;
                };
                let (Stmt::Expr(Expr::Path(path), None), prefix) =
                    inner.block.stmts.split_last()?
                else {
                    return None;
                };
                transfer = Some(path.path.get_ident()?);
                prefix
            }
            _ if early => statements.split_last()?.1,
            _ => statements,
        };
        for s in locals {
            match s {
                Stmt::Local(local) => {
                    let origin = frame.bind(local)?;
                    if frame.records[origin] != q["record"].as_str()? {
                        return None;
                    }
                    let Expr::Struct(v) = &*local.init.as_ref()?.expr else {
                        if origin >= values.len() {
                            return None;
                        }
                        continue;
                    };
                    // Only literal initializers are pure here. Never reorder effects.
                    if v.rest.is_some() || v.fields.len() != OBSERVATIONS.len() {
                        return None;
                    }
                    let mut fields = std::collections::BTreeMap::new();
                    for field in &v.fields {
                        let syn::Member::Named(name) = &field.member else { return None };
                        if fields.insert(name.to_string(), signed_literal(&field.expr)?).is_some() {
                            return None;
                        }
                    }
                    let [tag, live, keep] = OBSERVATIONS.map(|name| fields.remove(name));
                    values.push((tag?, live?, keep?));
                }
                _ => return None,
            }
        }
        let result = if early {
            returned(statements.last()?, [count, failure], point, &frame)?
        } else {
            fallback
        };
        let acquired: Vec<_> = values
            .iter()
            .map(|(id, _, keep)| json!([id, keep]))
            .collect();
        let outer = if let Some(name) = transfer {
            let (id, live, keep) = values[frame.take(name)?];
            json!([id, live, keep])
        } else {
            Value::Null
        };
        let mut exits = Vec::new();
        for origin in frame.unwind() {
            let (id, live, keep) = values[origin];
            exits.push(json!([id, live, keep]));
        }
        rows.insert(point, json!({"count":acquired.len(),"failure":point[1],"acquired":acquired,
            "outer_disposal":outer,"edge":if !outer.is_null() {"move"}else if early {"return"}else{"fallthrough"},"disposals":exits,"result":result}));
    }
    let rows = rows.into_values().collect::<Vec<_>>();
    Some(json!({"subject":digest(q.clone())?,"rows":rows}))
}

// Evaluate the canonical tokens independently of syn and the term projector.
// Every branch must select one unused point of the entire contract domain.
fn select_point(guard: &str, cap: u64, names: [&str; 2]) -> Option<(u64, u64)> {
    fn test(text: &str, n: u64, f: u64, [count, failure]: [&str; 2]) -> Option<bool> {
        let (left, right) = text.split_once(" == ")?;
        let operand = |token: &str| match token {
            name if name == count => Some((true, n)),
            name if name == failure => Some((true, f)),
            _ => {
                let integer = token.strip_suffix("i64")?.parse::<i64>().ok()?;
                (integer >= 0 && token == format!("{integer}i64")).then_some((false, integer as u64))
            }
        };
        let (a, x) = operand(left)?;
        let (b, y) = operand(right)?;
        (a != b).then_some(x == y)
    }
    let (left, right) = guard.split_once(" && ")?;
    let mut selected = None;
    for n in 0..=cap {
        for f in 0..=1 {
            if test(left, n, f, names)? && test(right, n, f, names)? && selected.replace((n, f)).is_some() {
                return None;
            }
        }
    }
    selected
}

// Independently reconstruct every token of the canonical program. Each
// disjoint guard selects exactly one block. Nothing after a normal exit
// observes an owner. A transferred owner is disposed only on the outer edge.
fn replay_for(q: &Value, proof: &Value, inputs: [&str; 2]) -> Option<bool> {
    let cap = q["cap"].as_u64()?;
    let rows = proof["rows"].as_array()?;
    if !(1..=3).contains(&cap)
        || rows.len() != 2 * (cap as usize + 1)
        || proof.as_object()?.len() != 2
        || proof["subject"] != digest(q.clone())?
    {
        return None;
    }
    let record = q["record"].as_str()?;
    let mut source = bounded_source(q)?.strip_prefix("{ ")?;
    let mut clean = true;
    let mut seen = std::collections::BTreeSet::new();
    let mut fallthrough = Vec::new();
    for _ in 0..rows.len() {
        let (guard, rest) = source.strip_prefix("if ")?.split_once(" { ")?;
        let (n, f) = select_point(guard, cap, inputs)?;
        if !seen.insert((n, f)) {
            return None;
        }
        source = rest;
        let row = &rows[(2 * n + f) as usize];
        let mut acquired = Vec::new();
        // Independent replay tracks the most recent binding position of
        // each acquisition, then sorts survivors by that position.
        let mut names = std::collections::BTreeMap::new();
        let mut positions = Vec::new();
        let mut tags = std::collections::BTreeSet::new();
        let mut shadowed = [false; 2];
        let mut moved = false;
        let mut position = 0;
        while let Some(rest) = source.strip_prefix("let ") {
            let (name, rhs) = rest.split_once(" = ")?;
            syn::parse_str::<syn::Ident>(name)
                .ok()
                .filter(|id| id == &name)?;
            if let Some(slot) = inputs.iter().position(|input| *input == name) {
                shadowed[slot] = true;
            }
            if let Some(inner) = rhs.strip_prefix("{ ") {
                if moved || position != 0 || f != 1 {
                    return None;
                }
                moved = true;
                source = inner;
                continue;
            }
            let (value, rest) = rhs.split_once(" ; ")?;
            source = rest;
            let origin = if value.contains(" { ") {
                let origin = acquired.len();
                // Independently recover the field values from the canonical
                // tokens, without taking the retained flag from the proof.
                let (pin, literal) = value.strip_prefix("Record_")?.split_once(" { ")?;
                if pin != record { return None; }
                let mut slots = [None; OBSERVATIONS.len()];
                for member in literal.strip_suffix(" }")?.split(" , ") {
                    let (name, operand) = member.split_once(" : ")?;
                    let slot = OBSERVATIONS.iter().position(|field| *field == name)?;
                    let digits = operand.strip_suffix("i64")?;
                    let number = if let Some(abs) = digits.strip_prefix("- ") {
                        format!("-{abs}").parse::<i64>().ok()?
                    } else {
                        digits.parse::<i64>().ok()?
                    };
                    let canonical = number.to_string().replace('-', "- ");
                    if digits != canonical || slots[slot].replace(number).is_some() {
                        return None;
                    }
                }
                let [Some(id), Some(1), Some(keep)] = slots else { return None };
                // Tags are observed data. Only the acquisition slot indexes
                // the local stack, independently of tag sign and ordering.
                if !tags.insert(id) || !matches!(keep, 0 | 1) { return None; }
                acquired.push(json!([id, keep]));
                positions.push(position);
                clean &= keep == 0;
                origin
            } else {
                let origin = names.remove(value)?;
                positions[origin] = position;
                origin
            };
            names.insert(name, origin);
            position += 1;
        }
        if acquired.len() != n as usize {
            return None;
        }
        let outer = if moved {
            let (name, rest) = source.split_once(" } ; ")?;
            source = rest;
            clean = false;
            Some(*names.get(name)?)
        } else {
            None
        };
        let release = |slot: usize| json!([acquired[slot][0], 1, acquired[slot][1]]);
        let mut order: Vec<_> = (0..positions.len()).filter(|i| Some(*i) != outer).collect();
        order.sort_unstable_by_key(|&i| std::cmp::Reverse(positions[i]));
        let disposals: Vec<_> = order.into_iter().map(release).collect();
        let outer = outer.map(release).unwrap_or(Value::Null);
        let edge = if let Some(tail) = source.strip_prefix("return ") {
            let (operand, rest) = tail.split_once(" ; ")?;
            if replay_result(operand, inputs, [n, f], shadowed)? != f {
                return None;
            }
            source = rest;
            if moved { "move" } else { "return" }
        } else {
            if moved { return None; }
            fallthrough.push([n, f]);
            "fallthrough"
        };
        source = source.strip_prefix("} ")?;
        if row
            != &json!({"count":n,"failure":f,"acquired":acquired,"disposals":disposals,
            "outer_disposal":outer,"edge":edge,"result":f})
        {
            return None;
        }
    }
    let operand = source.strip_prefix("return ")?.strip_suffix(" ; }")?;
    // Type-check even a final return unreachable in the admitted domain.
    replay_result(operand, inputs, [0, 0], [false; 2])?;
    for point in fallthrough {
        if replay_result(operand, inputs, point, [false; 2])? != point[1] {
            return None;
        }
    }
    Some(clean)
}

fn replay_result(
    operand: &str, inputs: [&str; 2], point: [u64; 2], shadowed: [bool; 2],
) -> Option<u64> {
    if let Some(slot) = inputs.iter().position(|name| *name == operand) {
        return (!shadowed[slot]).then_some(point[slot]);
    }
    let n = operand.strip_suffix("i64")?.parse::<u64>().ok()?;
    (n <= i64::MAX as u64 && operand == format!("{n}i64")).then_some(n)
}

fn interfaces(q: &Value) -> impl Iterator<Item = &Value> {
    std::iter::once(&q["interface"]).chain(q["aliases"].as_array().into_iter().flatten())
}

fn roles(q: &Value, proof: &Value) -> Vec<Value> {
    let conclusion = q["rules"].as_array().and_then(|pins| pins.last());
    let body = json!({"kind":"body_conformance","contract_hash":q["contract"],"rule_hash":conclusion,
        "implementation_hash":q["implementation"],"owner_proof":proof,"depends_on":"structure_cleanup"});
    let cleanup = json!({"kind":"structure_cleanup","implementation_hash":q["implementation"],
        "struct_impl_hash":q["record"],"disposer_hash":q["dispose"],"owner_proof":proof});
    let mut jobs = vec![cleanup, body];
    for interface in interfaces(q) {
        let mut public = jobs[1].clone();
        public["kind"] = json!("public_refinement");
        public["interface_hash"] = interface.clone();
        public["depends_on"] = json!("body_conformance");
        jobs.push(public);
    }
    jobs
}

pub(super) enum Plan {
    Checked(Vec<Value>),
    Counterexample(Value),
}

pub(super) fn plan(
    package: &Package,
    root: &str,
    record: &str,
    checks: &[Value],
    catalogs: &native::CallBindings,
    owners: &std::collections::BTreeMap<String, Option<String>>,
) -> Option<Plan> {
    let Subject { wire: q, names } = subject(package, root, record)?;
    let inputs = names.each_ref().map(String::as_str);
    if checks.len() != 1 + interfaces(&q).count()
        || !checks.contains(&json!({"kind":"body_conformance","contract_hash":q["contract"]}))
        || interfaces(&q).any(|id| !checks.contains(&json!({
            "kind":"public_refinement","contract_hash":q["contract"],"interface_hash":id
        })))
        || native::cleanup_provider(package, catalogs, owners, record, native::LINUX_X86_64).ok()? != q["dispose"]
    {
        return None;
    }
    let proof = produce_for(&q, inputs)?;
    Some(if replay_for(&q, &proof, inputs)? {
        Plan::Checked(roles(&q, &proof))
    } else {
        Plan::Counterexample(proof)
    })
}

fn complete_for(q: &Value, jobs: &[Value], inputs: [&str; 2]) -> bool {
    if jobs.len() != 2 + interfaces(q).count() {
        return false;
    }
    let proof = &jobs[0]["owner_proof"];
    replay_for(q, proof, inputs) == Some(true) && jobs == roles(q, proof).as_slice()
}

// The plan pins each root and its reachable record independently of the
// submitted roles. Check every group before marking any of them verified.
pub(super) fn validate(
    package: &Package, roots: &BTreeMap<String, String>, jobs: &mut [Value],
) -> Result<()> {
    let mut groups = BTreeMap::<&str, Vec<Value>>::new();
    for job in jobs.iter() {
        let root = job["implementation_hash"].as_str().unwrap_or_default();
        if roots.contains_key(root) {
            groups.entry(root).or_default().push(job.clone());
        } else if job.get("owner_proof").is_some() {
            return Err(sequence_proof::unsupported());
        }
    }
    for (root, record) in roots {
        let q = subject(package, root, record).ok_or_else(sequence_proof::unsupported)?;
        let group = groups.remove(root.as_str()).ok_or_else(sequence_proof::unsupported)?;
        if !complete_for(&q.wire, &group, q.names.each_ref().map(String::as_str)) {
            return Err(sequence_proof::unsupported());
        }
    }
    for job in jobs.iter_mut().filter(|job| job.get("owner_proof").is_some()) {
        job["status"] = json!("VERIFIED");
        job["solver_check"] = json!(false);
        job["solver"] = json!({"checker":"native-lexical-owner/1"});
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const INPUTS: [&str; 2] = ["count", "failure"];

    fn produce(q: &Value) -> Option<Value> {
        produce_for(q, INPUTS)
    }

    fn replay(q: &Value, proof: &Value) -> Option<bool> {
        replay_for(q, proof, INPUTS)
    }

    fn complete(q: &Value, jobs: &[Value]) -> bool {
        complete_for(q, jobs, INPUTS)
    }

    fn query() -> Value {
        let source=concat!("{ if count == 0i64 && failure == 0i64 { } ",
            "if count == 0i64 && failure == 1i64 { return 1i64 ; } ",
            "if count == 1i64 && failure == 0i64 { let owner0 = Record_r { tag : 0i64 , live : 1i64 , keep : 0i64 } ; } ",
            "if count == 1i64 && failure == 1i64 { let owner0 = Record_r { tag : 0i64 , live : 1i64 , keep : 0i64 } ; return 1i64 ; } return 0i64 ; }");
        let pin = "a".repeat(64);
        let source = source.replace("Record_r", &format!("Record_{pin}"));
        json!({"body":source,"cap":1,"record":pin,"dispose":"d","version":"v","rules":["a","b","c"]})
    }

    fn two_owners(normal: &str, early: &str) -> Value {
        let mut q = query();
        let pin = q["record"].as_str().unwrap();
        let body = q["body"]
            .as_str()
            .unwrap()
            .strip_suffix("return 0i64 ; }")
            .unwrap();
        let pair = format!("let left = Record_{pin} {{ tag : 0i64 , live : 1i64 , keep : 0i64 }} ; let right = Record_{pin} {{ tag : 1i64 , live : 1i64 , keep : 0i64 }} ;");
        q["body"] = json!(format!("{body}if count == 2i64 && failure == 0i64 {{ {normal} }} if count == 2i64 && failure == 1i64 {{ {early} return 1i64 ; }} return 0i64 ; }}").replace("PAIR", &pair));
        q["cap"] = json!(2);
        q
    }

    #[test]
    fn local_moves_preserve_exact_record_origins() {
        let a = "1".repeat(64);
        let b = "2".repeat(64);
        let block: syn::Block = syn::parse_str(&format!(
            "{{ let x = Record_{a} {{ part: 4u8 }}; let y = Record_{b} {{}}; let z = x; let x = y; }}"
        )).unwrap();
        let mut frame = Locals::default();
        for (stmt, origin) in block.stmts.iter().zip([0, 1, 0, 1]) {
            let syn::Stmt::Local(local) = stmt else {
                panic!()
            };
            assert_eq!(frame.bind(local), Some(origin));
        }
        assert_eq!(frame.records, [a, b]);
        assert_eq!(frame.unwind().collect::<Vec<_>>(), [1, 0]);
    }

    #[test]
    fn binding_position_orders_cleanup_on_both_exits() {
        let q = two_owners(
            "PAIR let tmp = left ; let last = tmp ;",
            "PAIR let right = left ;",
        );
        let proof = produce(&q).unwrap();
        for i in [4, 5] {
            assert_eq!(proof["rows"][i]["disposals"], json!([[0, 1, 0], [1, 1, 0]]));
        }
        assert!(complete(&q, &roles(&q, &proof)));
        let mut reordered = proof.clone();
        reordered["rows"][4]["disposals"]
            .as_array_mut()
            .unwrap()
            .reverse();
        assert!(!complete(&q, &roles(&q, &reordered)));
        let renamed = two_owners(
            "PAIR let tmp = left ; let other = tmp ;",
            "PAIR let right = left ;",
        );
        assert_eq!(replay(&renamed, &proof), None);
    }

    #[test]
    fn block_result_moves_only_the_named_owner() {
        let q = two_owners("PAIR", "let destination = { PAIR left } ;");
        let mut proof = produce(&q).unwrap();
        assert_eq!(proof["rows"][5]["disposals"], json!([[1, 1, 0]]));
        assert_eq!(proof["rows"][5]["outer_disposal"], json!([0, 1, 0]));
        assert_eq!(replay(&q, &proof), Some(false));
        proof["rows"][5]["outer_disposal"] = json!([1, 1, 0]);
        assert_eq!(replay(&q, &proof), None);
    }

    #[test]
    fn rejected_moves_and_mismatched_types() {
        let good = two_owners("PAIR", "PAIR");
        let proof = produce(&good).unwrap();
        for q in [
            two_owners("PAIR let a = missing ;", "PAIR"),
            two_owners("PAIR let a = left ; let b = left ;", "PAIR"),
            two_owners(
                "PAIR let right = left ; let a = right ; let b = right ;",
                "PAIR",
            ),
            two_owners("PAIR", "let moved = { PAIR missing } ;"),
            {
                let mut q = good.clone();
                q["record"] = json!("b".repeat(64));
                q
            },
        ] {
            assert!(produce(&q).is_none());
            let mut forged = proof.clone();
            forged["subject"] = json!(digest(q.clone()).unwrap());
            assert_eq!(replay(&q, &forged), None);
        }
    }

    #[test]
    fn guard_partition_is_independent_of_source_order_and_equality_orientation() {
        let original = query();
        let reference = produce(&original).unwrap();
        let mut changed = original.clone();
        let source = original["body"].as_str().unwrap();
        let (first, rest) = source.strip_prefix("{ ").unwrap().split_once("} ").unwrap();
        let (second, rest) = rest.split_once("} ").unwrap();
        let first = first.replace("count == 0i64 && failure == 0i64", "0i64 == failure && 0i64 == count");
        changed["body"] = json!(format!("{{ {second}}} {first}}} {rest}"));
        assert_ne!(original, changed);
        let proof = produce(&changed).unwrap();
        assert_eq!(proof["rows"], reference["rows"]);
        assert_eq!(replay(&changed, &reference), None);
        assert_eq!(replay(&changed, &proof), Some(true));
        for invalid in [
            "count == 0i64 && failure == 1i64",
            "count == 0i64 && count == 0i64",
            "count == 0i64 && failure == 2i64",
            "count == 0i64 && typo == 0i64",
            "count == 0i64 && failure == 0u64",
        ] {
            let mut bad = original.clone();
            bad["body"] = json!(source.replacen("count == 0i64 && failure == 0i64", invalid, 1));
            assert!(produce(&bad).is_none());
            let mut forged = reference.clone();
            forged["subject"] = json!(digest(bad.clone()).unwrap());
            assert_eq!(replay(&bad, &forged), None);
        }
    }

    #[test]
    fn result_binding_respects_the_exit_scope() {
        let mut q = query();
        let original = q["body"].as_str().unwrap().to_owned();
        q["body"] = json!(original.replace("return 1i64", "return failure"));
        let proof = produce(&q).unwrap();
        assert_eq!(replay(&q, &proof), Some(true));
        q["body"] = json!(q["body"].as_str().unwrap().replace("let owner0", "let failure"));
        assert!(produce(&q).is_none());
        let mut forged = proof;
        forged["subject"] = json!(digest(q.clone()).unwrap());
        assert_eq!(replay(&q, &forged), None);
    }

    #[test]
    fn named_initializers_are_total_unique_and_order_independent() {
        let q = query();
        let proof = produce(&q).unwrap();
        let original = "tag : 0i64 , live : 1i64 , keep : 0i64";
        let change = |literal: &str| {
            let mut candidate = q.clone();
            candidate["body"] = json!(q["body"].as_str().unwrap().replace(original, literal));
            assert_ne!(candidate, q);
            candidate
        };
        let reordered = change("keep : 0i64 , tag : 0i64 , live : 1i64");
        let updated = produce(&reordered).unwrap();
        assert_eq!(proof["rows"], updated["rows"]);
        assert_eq!(replay(&reordered, &proof), None);
        assert_eq!(replay(&reordered, &updated), Some(true));
        for invalid in [
            "tag : 0i64 , live : 1i64 , tag : 0i64",
            "tag : 0i64 , live : 1i64",
            "tag : 0i64 , live : 1i64 , spare : 0i64",
            "tag : 0i64 , live : 1u64 , keep : 0i64",
        ] {
            let bad = change(invalid);
            assert!(produce(&bad).is_none());
            let mut forged = proof.clone();
            forged["subject"] = json!(digest(bad.clone()).unwrap());
            assert_eq!(replay(&bad, &forged), None);
        }
    }

    #[test]
    fn resource_tags_are_unique_signed_values_not_stack_positions() {
        let mut q = two_owners("PAIR", "PAIR");
        let original = q["body"].as_str().unwrap().to_owned();
        q["body"] = json!(original.replace("tag : 1i64", "tag : - 9223372036854775808i64"));
        let proof = produce(&q).unwrap();
        assert_eq!(proof["rows"][4]["disposals"][0][0], i64::MIN);
        assert_eq!(replay(&q, &proof), Some(true));
        for tag in ["0i64", "9223372036854775808i64", "- 9223372036854775809i64"] {
            q["body"] = json!(original.replace("tag : 1i64", &format!("tag : {tag}")));
            let mut forged = proof.clone();
            forged["subject"] = json!(digest(q.clone()).unwrap());
            assert_eq!(replay(&q, &forged), None);
            if let Some(candidate) = produce(&q) {
                assert_eq!(replay(&q, &candidate), None);
            }
        }
    }

    #[test]
    fn every_export_needs_its_own_refinement() {
        let mut q = query();
        q["interface"] = json!("a");
        let original = produce(&q).unwrap();
        q["aliases"] = json!(["b", "c"]);
        let proof = produce(&q).unwrap();
        let mut jobs = roles(&q, &proof);
        assert!(complete(&q, &jobs));
        assert!(!complete(&q, &roles(&q, &original)));
        assert!(!complete(&q, &jobs[..4]));
        jobs[4] = jobs[3].clone();
        assert!(!complete(&q, &jobs));
    }

    #[test]
    fn stale_or_incomplete() {
        let q = query();
        let proof = produce(&q).unwrap();
        assert_eq!(replay(&q, &proof), Some(true));
        let mut jobs = roles(&q, &proof);
        assert!(complete(&q, &jobs));
        for n in 0..3 {
            assert!(!complete(&q, &jobs[..n]));
        }
        jobs[1]["depends_on"] = Value::Null;
        assert!(!complete(&q, &jobs));
        for key in ["dispose", "record", "version", "rules", "body"] {
            let mut stale = q.clone();
            stale[key] = json!("other");
            assert_eq!(replay(&stale, &proof), None);
        }
        for bad in [
            json!([]),
            json!([[0, 1, 0], [0, 1, 0]]),
            json!([[0, 1, 1]]),
            json!([[1, 1, 0]]),
        ] {
            let mut p = proof.clone();
            p["rows"][3]["disposals"] = bad;
            assert_eq!(replay(&q, &p), None);
        }
        let mut p = proof.clone();
        p["rows"].as_array_mut().unwrap().swap(2, 3);
        assert_eq!(replay(&q, &p), None);
    }

    #[test]
    fn false_and_unsupported() {
        let mut q = query();
        let body = q["body"].as_str().unwrap().to_owned();
        q["body"] = json!(body.replace("keep : 0i64", "keep : 1i64"));
        let proof = produce(&q).unwrap();
        assert_eq!(replay(&q, &proof), Some(false));
        q["body"] = json!(body.replace("return 1i64", "return 0i64"));
        assert_eq!(replay(&q, &produce(&q).unwrap()), None);
        q["body"] = json!(" ".repeat(4097));
        assert!(produce(&q).is_none());
    }
}

#[test]
fn resolve_cleanup_from_the_exact_declaration() {
    use llmlang_spg::structure::{CopyPolicy, Declaration};
    let mut ty: Declaration = serde_json::from_value(json!({
        "name":"group-x.streams.Held","parents":[],"fields":[{"name":"active","type":"I64"}],
        "copy_policy":"forbidden","cleanup":"retire"
    })).unwrap();
    let interface = super::native_record::cleanup_interface;
    assert_eq!(interface(&ty).unwrap(), "group-x.streams.Held.retire");
    ty.cleanup = Some("return_slot".into());
    assert_eq!(interface(&ty).unwrap(), "group-x.streams.Held.return_slot");
    ty.copy_policy = CopyPolicy::Copyable;
    assert!(interface(&ty).is_err());
    ty.copy_policy = CopyPolicy::Forbidden;
    for operation in [None, Some(""), Some("another.retire"), Some("bad-name")] {
        ty.cleanup = operation.map(str::to_string);
        assert!(interface(&ty).is_err());
    }
}
