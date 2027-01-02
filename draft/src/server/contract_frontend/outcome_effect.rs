//! Read-only ADR-091 structural inspection. No MCP or package encoding is
//! selected until a language definition adopts the rule. The result is
//! diagnostic IR only, with no proof or authority attached.
#[cfg(test)]
mod obligations;
mod logical_rules;
pub use logical_rules::stage;
#[cfg(test)]
mod intervals;
pub mod pure_match;
pub mod exit_projection;
pub use exit_projection::inspect_staged;

use super::{
    expression_layout, json, valid_identifier, BTreeMap, Bindings, Kind, Origin, Parser, Sort, Term,
    Value,
};
use crate::changes::contract_identity;
use crate::changes::rule_identity;
use std::collections::BTreeSet;

#[derive(Debug, PartialEq)]
enum Failure {
    Invalid,
    Unsupported,
}
use Failure::*;
type Check<T> = Result<T, Failure>;

#[derive(Clone, Copy)]
pub enum Outcome<'a> {
    Value,
    Error(&'a str),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Reads,
    Writes,
    Initializes,
}
#[derive(Clone, Copy)]
pub enum Disposition {
    Retain,
    Consume,
    Quarantine,
}
#[derive(Clone, Copy)]
pub enum Clause<'a> {
    /// Access, parameter name, inclusive lower and exclusive upper expressions.
    Region(Access, &'a str, &'a str, &'a str),
    Owner(Disposition, &'a [&'a str]),
}
/// Outcome, scalar guard expression and unordered effect clauses.
pub struct Block<'a>(pub Outcome<'a>, pub &'a str, pub &'a [Clause<'a>]);

// Only the scalar/byte subset can be derived here. A future resolver must
// supply the closed set of owned paths and admitted releases separately.
#[derive(Default)]
struct Scope {
    entries: Bindings,
    owners: BTreeMap<Vec<String>, bool>, // release admitted
    errors: BTreeSet<String>,
    result: Option<Sort>,
}

type CheckedRegion = (Access, String, Term, Term);

struct CheckedBlock {
    guard: Term,
    regions: Vec<CheckedRegion>,
}

struct CheckedClauses {
    encoded: Vec<Value>,
    exact_containment: bool,
    regions: Vec<CheckedRegion>,
}

enum ParameterContext {
    Effect,
    PureMatch,
}

impl ParameterContext {
    fn allows(&self, name: &str) -> bool {
        if !valid_identifier(name) || super::reserved_parameter(name) {
            return false;
        }
        match self {
            Self::Effect => true,
            Self::PureMatch => {
                !name.starts_with("builtin__")
                    && !matches!(name, "_" | "match" | "Some" | "Ok" | "Err")
                    && syn::parse_str::<syn::Ident>(name).is_ok()
            }
        }
    }
}

// Both staged syntaxes consume resolved signature records. Only the pure
// inspector recognizes the historical ByteSlice view and opaque shapes.
fn parameters(sig: &Value, context: ParameterContext) -> Check<Bindings> {
    let mut entries = Bindings::default();
    for param in sig["parameters"].as_array().ok_or(Invalid)? {
        let name = param["name"].as_str().ok_or(Invalid)?;
        if !context.allows(name) || entries.contains(name) {
            return Err(Invalid);
        }
        let kind = match param["type"].as_str() {
            Some("&[U8]") => Kind::Slice { exclusive: false },
            Some("&mut [U8]") => Kind::Slice { exclusive: true },
            Some("ByteSlice") if matches!(context, ParameterContext::PureMatch) => {
                Kind::Slice { exclusive: false }
            }
            ty => match ty.and_then(|t| Sort::from_type(t).ok()) {
                Some(sort) => Kind::Scalar(sort),
                None if matches!(context, ParameterContext::PureMatch) => Kind::Opaque,
                None => return Err(Unsupported),
            },
        };
        entries.parameter(name, kind).map_err(|_| Unsupported)?;
    }
    Ok(entries)
}

impl Scope {
    fn from_signature(sig: &Value) -> Check<Self> {
        if sig.get("safety").is_some()
            || sig.get("callable_kind").is_some()
            || sig.get("type_parameters").is_some()
        {
            return Err(Unsupported);
        }
        let mut scope = Scope::default();
        scope.entries = parameters(sig, ParameterContext::Effect)?;
        scope.result =
            Some(Sort::from_type(sig["result"].as_str().ok_or(Unsupported)?).map_err(|_| Unsupported)?);
        Ok(scope)
    }

    fn symbols(&self, outcome: Outcome) -> Bindings {
        let mut symbols = self.entries.clone();
        if let (Outcome::Value, Some(sort)) = (outcome, self.result) {
            symbols.bind_result(sort);
        }
        symbols
    }

    fn expression(&self, symbols: &Bindings, source: &str, expected: Sort) -> Check<Term> {
        let layout = expression_layout(source).map_err(|_| Invalid)?;
        let mut parser = Parser::new(&layout, symbols);
        parser.entry_lengths = true;
        let term = parser.expression(0, 0).map_err(|_| Invalid)?;
        if parser.next.is_some() || term.sort() != expected {
            return Err(Invalid);
        }
        Ok(term)
    }

    fn bound(&self, symbols: &Bindings, source: &str) -> Check<Term> {
        let term = self.expression(symbols, source, Sort::Int)?;
        if let Term::Apply("negate", _, args, _) = &term {
            if matches!(args.as_slice(), [Term::Int(n)] if n != "0") {
                return Err(Invalid);
            }
        }
        Ok(term)
    }

    #[cfg(test)]
    fn clauses(&self, symbols: &Bindings, clauses: &[Clause]) -> Check<Vec<Value>> {
        Ok(self.exact_clauses(symbols, clauses)?.encoded)
    }

    fn exact_clauses(&self, symbols: &Bindings, clauses: &[Clause]) -> Check<CheckedClauses> {
        let checked = self.checked_clauses(symbols, clauses)?;
        // The fingerprint alone cannot discharge more general containment.
        if !checked.exact_containment {
            return Err(Unsupported);
        }
        Ok(checked)
    }

    fn checked_clauses(&self, symbols: &Bindings, clauses: &[Clause]) -> Check<CheckedClauses> {
        let mut regions = Vec::new();
        let mut seen = BTreeSet::new();
        let mut encoded = BTreeMap::new();
        let mut writes = BTreeSet::new();
        let mut initializes = BTreeSet::new();
        for clause in clauses {
            let ir = match *clause {
                Clause::Region(kind, name, lo, hi) => {
                    let (_, exclusive) = self.entries.slice(name).ok_or(Invalid)?;
                    if !exclusive && !matches!(kind, Access::Reads) {
                        return Err(Invalid);
                    }
                    let lo = self.bound(symbols, lo)?;
                    let hi = self.bound(symbols, hi)?;
                    if let (Term::Int(a), Term::Int(b)) = (&lo, &hi) {
                        if (a.len(), a) > (b.len(), b) {
                            return Err(Invalid);
                        }
                    }
                    let interval = json!([name, lo.ir(), hi.ir()]);
                    regions.push((kind, name.into(), lo, hi));
                    let op = match kind {
                        Access::Reads => "reads",
                        Access::Writes => {
                            writes.insert(interval.to_string());
                            "writes"
                        }
                        Access::Initializes => {
                            initializes.insert(interval.to_string());
                            "initializes"
                        }
                    };
                    json!([op, interval])
                }
                Clause::Owner(kind, path) => {
                    let key: Vec<String> = path.iter().map(|s| s.to_string()).collect();
                    let release = *self.owners.get(&key).ok_or(Invalid)?;
                    if path.is_empty()
                        || path.iter().any(|s| !valid_identifier(s))
                        || self.entries.contains(path[0])
                        || !seen.insert(key)
                    {
                        return Err(Invalid);
                    }
                    let op = match kind {
                        Disposition::Retain => "retain",
                        Disposition::Quarantine => "quarantine",
                        Disposition::Consume if release => "consume",
                        Disposition::Consume => return Err(Unsupported),
                    };
                    json!([op, path])
                }
            };
            if encoded.insert(ir.to_string(), ir).is_some() {
                return Err(Invalid);
            }
        }
        if seen.len() != self.owners.len() {
            return Err(Invalid);
        }
        Ok(CheckedClauses {
            encoded: encoded.into_values().collect(),
            exact_containment: initializes.is_subset(&writes),
            regions,
        })
    }
}

/// No current profile may use these rules as a verified premise.
/// The diagnostic encoding is deliberately output-only.
#[derive(Debug, serde::Serialize)]
#[serde(tag = "status", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Inspection {
    Unsupported { canonical_rules: Vec<Value> },
}

/// Inspect proposed blocks against a loaded unified package interface.
/// Resolve the public declaration and its error labels without selecting
/// a provider. Nothing is added to CONTRACTS or CONTRACT_RULES.
pub fn inspect(
    package: &llmlang_spg::Package,
    interface_hash: &str,
    blocks: &[Block],
) -> Result<Inspection, crate::ServerError> {
    if !package.is_unified_profile() {
        return Err(crate::ServerError::new(
            "UnsupportedProfile",
            "expected a unified declaration",
        ));
    }
    let interface = package
        .tables
        .get("interfaces")
        .and_then(|rows| rows.get(interface_hash))
        .ok_or_else(|| super::invalid("missing outcome_effect interface"))?;
    let api = llmlang_spg::semantic_identity::UnifiedInterface::from_row(interface_hash, interface)
        .map_err(|_| super::invalid("invalid outcome_effect interface"))?;
    if !package.tables.contains_key("function_signatures") {
        return Err(super::invalid("missing signature table"));
    }
    let signature = package
        .function_signature(interface)
        .map_err(|_| super::invalid("unresolved outcome_effect signature"))?;
    let contract = &api.public_contract_hash;
    if !package
        .tables
        .get("contracts")
        .and_then(|rows| rows.get(contract))
        .is_some_and(|row| {
            row["contract_kind"] == "function"
                && row["contract_hash"] == *contract
                && row["state_signature"].is_null()
        })
    {
        return Err(super::invalid("expected a public function contract"));
    }
    // Diagnose only the exact loaded declaration. Recompute membership from
    // canonical row contents so a dropped error cannot silently shrink scope.
    let mut labels = Vec::new();
    let mut hashes = BTreeSet::new();
    let prefix = format!("{contract}:");
    let rows = package
        .tables
        .get("contract_rules")
        .ok_or_else(|| super::invalid("missing rule table"))?;
    for (key, row) in rows {
        if !key.starts_with(&prefix) && row["contract_hash"] != *contract {
            continue;
        }
        let mut content = row.clone();
        let fields = content
            .as_object_mut()
            .ok_or_else(|| super::invalid("invalid rule row"))?;
        fields.remove("contract_hash");
        fields.remove("rule_hash");
        let hash = rule_identity(&content)?;
        if row["contract_hash"] != *contract || row["rule_hash"] != hash || *key != format!("{prefix}{hash}")
        {
            return Err(super::invalid("inconsistent rule identity"));
        }
        hashes.insert(hash);
        if row["kind"] == "error_declaration" {
            labels.push(
                row["error_label"]
                    .as_str()
                    .ok_or_else(|| super::invalid("missing error label"))?,
            );
        }
    }
    if contract_identity(&package.manifest, "function", &Value::Null, hashes.iter())? != *contract {
        return Err(super::invalid("incomplete public contract"));
    }
    inspect_signature(&signature, &labels, blocks)
}

fn inspect_signature(
    signature: &llmlang_spg::FunctionSignature,
    declared_errors: &[&str],
    blocks: &[Block],
) -> Result<Inspection, crate::ServerError> {
    Ok(inspect_blocks(signature, declared_errors, blocks)?.0)
}

// Preserve source order for the typed projection alongside the independently
// sorted diagnostic rules. Both come from the same checked expressions.
fn inspect_blocks(
    signature: &llmlang_spg::FunctionSignature,
    declared_errors: &[&str],
    blocks: &[Block],
) -> Result<(Inspection, Vec<CheckedBlock>), crate::ServerError> {
    let structural = || -> Check<_> {
        llmlang_spg::function_signature_text(&signature.typed).map_err(|_| Invalid)?;
        let mut scope = Scope::from_signature(&signature.typed)?;
        for label in declared_errors {
            if !valid_identifier(label) || !scope.errors.insert((*label).into()) {
                return Err(Invalid);
            }
        }
        if blocks
            .iter()
            .any(|b| b.2.iter().any(|c| matches!(c, Clause::Owner(..))))
        {
            return Err(Unsupported);
        }
        canonical_rules(&scope, blocks)
    };
    match structural() {
        Ok((rules, checked)) => Ok((Inspection::Unsupported {
            canonical_rules: rules.into_values().collect(),
        }, checked)),
        Err(Invalid) => Err(super::invalid("invalid outcome_effect clause, scope or outcome")),
        Err(Unsupported) => Err(crate::ServerError::new(
            "UnsupportedProfile",
            "outcome_effect needs additional type, ownership or verification context",
        )),
    }
}

// The keys impose the same deterministic order as the unified function
// contract envelope. Never create a stored contract in an existing profile.
fn canonical_rules(
    scope: &Scope, blocks: &[Block],
) -> Check<(BTreeMap<String, Value>, Vec<CheckedBlock>)> {
    let mut checked = Vec::with_capacity(blocks.len());
    let mut cases = BTreeSet::new();
    let mut outcomes = BTreeSet::new();
    let mut unconditional = BTreeSet::new();
    let mut rules = BTreeMap::new();
    for Block(outcome, guard, clauses) in blocks {
        let symbols = scope.symbols(*outcome);
        let label = match outcome {
            Outcome::Value => None,
            Outcome::Error(label) if valid_identifier(label) && scope.errors.contains(*label) => Some(*label),
            _ => return Err(Invalid),
        };
        let guard = scope.expression(&symbols, guard, Sort::Bool)?;
        let all = matches!(guard, Term::Bool(true));
        let guard_ir = guard.ir();
        if !cases.insert((label, guard_ir.to_string())) {
            return Err(Invalid);
        }
        let clauses = scope.exact_clauses(&symbols, clauses)?;
        if !outcomes.insert(label) && (all || unconditional.contains(&label)) {
            // The additional case would have to be infeasible.
            return Err(Unsupported);
        }
        if all {
            unconditional.insert(label);
        }
        let rule = json!({
            "kind":"outcome_effect",
            "outcome":if label.is_some() {"error"} else {"value"},
            "label":label,"guard":guard_ir,"clauses":clauses.encoded
        });
        checked.push(CheckedBlock { guard, regions: clauses.regions });
        let key = rule_identity(&rule).map_err(|_| Unsupported)?;
        if rules.insert(key, rule).is_some() {
            return Err(Invalid);
        }
    }
    if !outcomes.contains(&None) || outcomes.len() != scope.errors.len() + 1 {
        return Err(Invalid);
    }
    Ok((rules, checked))
}

#[cfg(test)]
fn fingerprint(manifest: &llmlang_spg::Manifest, closed: Option<&Scope>, blocks: &[Block]) -> Check<String> {
    let (rules, _) = canonical_rules(closed.ok_or(Unsupported)?, blocks)?;
    contract_identity(manifest, "function", &Value::Null, rules.keys()).map_err(|_| Unsupported)
}

#[cfg(test)]
use Access::*;
#[cfg(test)]
use Clause::*;
#[cfg(test)]
use Disposition::*;
#[cfg(test)]
use Outcome::{Error, Value as Success};

// Parsing a signature independently makes no claim about snapshot validity.
#[cfg(test)]
fn manifest() -> llmlang_spg::Manifest {
    llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: BTreeMap::new(),
    }
}

#[cfg(test)]
fn append_declaration() -> (Value, Value) {
    let (sig, rule, _) = crate::sequence_proof::outcome_trace::stdlib_byte("stdlib.append_byte");
    assert_eq!(
        llmlang_spg::function_signature_text(&sig).unwrap(),
        r#"(dst: "&mut [U8]", prefix: USize, byte: U8) -> USize"#
    );
    assert_eq!(rule["predicate"], "append_initialized_byte(dst, prefix, byte)");
    (sig, rule)
}

#[cfg(test)]
fn append() -> (llmlang_spg::Manifest, Scope) {
    let m = manifest();
    let (sig, rule) = append_declaration();
    assert!(crate::byte_update::covers(&sig) && crate::byte_update::matches_rule(&sig, &rule));
    (m, Scope::from_signature(&sig).unwrap())
}

#[test]
fn append_identity_is_structural() {
    let (m, s) = append();
    let digest = |blocks: &[Block]| fingerprint(&m, Some(&s), blocks).unwrap();
    let w = Region(Writes, "dst", "prefix", "prefix + 1");
    let i = Region(Initializes, "dst", "prefix", "prefix+1");
    let full = || Block(Success, "prefix >= len(dst)", &[]);
    let hash = digest(&[Block(Success, "prefix < len(dst)", &[w, i]), full()]);
    assert_eq!(
        hash,
        digest(&[full(), Block(Success, "(prefix<len( dst ))", &[i, w])])
    );
    assert_ne!(
        hash,
        digest(&[Block(Success, "len(dst) > prefix", &[w, i]), full()])
    );
    assert_ne!(
        hash,
        digest(&[
            Block(
                Success,
                "prefix < len(dst)",
                &[
                    Region(Writes, "dst", "0", "prefix+1"),
                    Region(Initializes, "dst", "0", "prefix+1")
                ]
            ),
            full()
        ])
    );
    assert_eq!(
        fingerprint(&m, Some(&s), &[Block(Success, "True", &[w, w])]),
        Err(Invalid)
    );
    assert_eq!(
        fingerprint(&m, Some(&s), &[Block(Success, "True", &[i])]),
        Err(Unsupported)
    );
    assert_eq!(fingerprint(&m, Some(&s), &[full(), full()]), Err(Invalid));
    assert_eq!(
        fingerprint(&m, Some(&s), &[full(), Block(Success, "True", &[])]),
        Err(Unsupported)
    );
    let mut ordinary = Parser::new("len(dst)", &s.entries);
    assert!(ordinary.expression(0, 0).is_err());
}

#[test]
fn scopes_and_permissions_are_checked_even_for_false_guards() {
    let (m, mut s) = append();
    s.errors.insert("E".into());
    let write = Region(Writes, "dst", "0", "result");
    let check = |v: &[Clause], e: &[Clause], guard: &str| {
        fingerprint(
            &m,
            Some(&s),
            &[Block(Success, "True", v), Block(Error("E"), guard, e)],
        )
    };
    assert!(check(&[write], &[], "True").is_ok());
    assert_eq!(check(&[], &[write], "False"), Err(Invalid));
    for bad in [
        "result == 0",
        "prefix",
        "len(byte) == 0",
        "True trailing",
        "dst == dst",
    ] {
        assert_eq!(check(&[], &[], bad), Err(Invalid));
    }
    for bad in [
        Region(Reads, "byte", "0", "1"),
        Region(Writes, "dst", "False", "1"),
        Region(Reads, "dst", "2", "1"),
        Region(Reads, "dst", "-1", "1"),
    ] {
        assert_eq!(check(&[], &[bad], "False"), Err(Invalid));
    }
    assert_eq!(
        fingerprint(&m, Some(&s), &[Block(Success, "True", &[])]),
        Err(Invalid)
    );
    let (mut shared_sig, _) = append_declaration();
    shared_sig["parameters"][0]["type"] = json!("&[U8]");
    s.entries = Scope::from_signature(&shared_sig).unwrap().entries;
    let shared = |access| {
        fingerprint(
            &m,
            Some(&s),
            &[
                Block(Success, "True", &[Region(access, "dst", "0", "result")]),
                Block(Error("E"), "True", &[]),
            ],
        )
    };
    assert!(shared(Reads).is_ok());
    assert_eq!(shared(Writes), Err(Invalid));
}

#[test]
fn each_resolved_owner_needs_one_disposition() {
    let m = manifest();
    let mut s = Scope::default();
    let path = &["handle", "owner"];
    let check = |s: &Scope, c: &[Clause]| fingerprint(&m, Some(s), &[Block(Success, "True", c)]);
    s.owners.insert(vec!["handle".into(), "owner".into()], false);
    let keep = Owner(Retain, path);
    let release = Owner(Consume, path);
    assert_eq!(check(&s, &[]), Err(Invalid));
    assert_eq!(check(&s, &[keep, Owner(Quarantine, path)]), Err(Invalid));
    assert_eq!(check(&s, &[release]), Err(Unsupported));
    s.owners.values_mut().for_each(|allowed| *allowed = true);
    assert_ne!(check(&s, &[keep]).unwrap(), check(&s, &[release]).unwrap());
    assert_ne!(
        check(&s, &[keep]).unwrap(),
        check(&s, &[Owner(Quarantine, path)]).unwrap()
    );
}

#[test]
fn close_scalar_results_do_not_model_errno_or_ownership() {
    // libc::close, 465535529e0074e5b041e5f10527172ca8c8218c07da89f880c9dfc70b38f837
    let m = manifest();
    let sig = llmlang_spg::parse_function_signature(&m, "(fd: I32) -> I32")
        .unwrap()
        .typed;
    assert_eq!(sig["parameters"][0]["name"], "fd");
    let s = Scope::from_signature(&sig).unwrap();
    let blocks = [
        Block(Success, "result == 0", &[]),
        Block(Success, "result == -1", &[]),
    ];
    // Check expression shape separately. The ambient slot prevents closure.
    let mut symbols = s.entries.clone();
    symbols.bind_result(s.result.unwrap());
    for b in &blocks {
        assert!(s.expression(&symbols, b.1, Sort::Bool).is_ok());
    }
    assert_eq!(fingerprint(&m, None, &blocks), Err(Unsupported));
    assert_eq!(s.clauses(&symbols, &[Owner(Consume, &["fd"])]), Err(Invalid));
    assert_eq!(
        fingerprint(&m, Some(&s), &[Block(Error("E"), "True", &[])]),
        Err(Invalid)
    );
}

#[test]
fn inspect_package_declaration_without_registering_a_rule() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/0003-calculator");
    let package = llmlang_spg::load(&path, crate::VERSIONS, Default::default()).unwrap();
    let (key, api) = package.tables["interfaces"]
        .iter()
        .find(|(_, r)| r["name"] == "0003-calculator.add")
        .unwrap();
    let sig = package.function_signature(api).unwrap();
    let arg = sig.typed["parameters"][0]["name"].as_str().unwrap();
    let a = format!("result >= {arg}");
    let b = format!("result < {arg}");
    let error = package.tables["contract_rules"]
        .values()
        .find(|rule| {
            rule["contract_hash"] == api["public_contract_hash"] && rule["kind"] == "error_declaration"
        })
        .unwrap()["error_label"]
        .as_str()
        .unwrap();
    let run = |cases: &[Block]| {
        let mut blocks = vec![Block(Error(error), "True", &[])];
        blocks.extend(cases.iter().map(|b| Block(b.0, b.1, b.2)));
        serde_json::to_value(crate::outcome_effect::inspect(&package, key, &blocks).unwrap()).unwrap()
    };
    assert!(inspect(&package, key, &[Block(Success, "True", &[])]).is_err());
    assert!(inspect(
        &package,
        key,
        &[
            Block(Success, "True", &[]),
            Block(Error(error), "result == 0", &[])
        ]
    )
    .is_err());
    let one = run(&[Block(Success, &a, &[]), Block(Success, &b, &[])]);
    assert_eq!(one["status"], "UNSUPPORTED");
    assert_eq!(one["canonical_rules"][0]["kind"], "outcome_effect");
    assert_eq!(
        one,
        run(&[Block(Success, &b, &[]), Block(Success, &format!("({a})"), &[])])
    );
    assert!(inspect_signature(&sig, &[], &[Block(Success, "result", &[])]).is_err());
    assert!(inspect_signature(
        &sig,
        &[],
        &[Block(Success, "True", &[Region(Writes, arg, "0", "1")])]
    )
    .is_err());
    let mut incomplete = package.clone();
    incomplete
        .tables
        .get_mut("contract_rules")
        .unwrap()
        .retain(|_, r| r["kind"] != "error_declaration");
    assert!(inspect(&incomplete, key, &[Block(Success, "True", &[])]).is_err());
}

#[test]
fn structural_regions_are_sorted_typed_values_only() {
    let (typed, _) = append_declaration();
    let sig = llmlang_spg::FunctionSignature { typed };
    let mut malformed = sig.clone();
    malformed.typed["parameters"][0]["permission"] = json!("exclusive");
    assert_eq!(
        inspect_signature(&malformed, &[], &[Block(Success, "True", &[])])
            .unwrap_err()
            .code,
        "ValidationFailed"
    );
    let w = Region(Writes, "dst", "prefix", "prefix + 1");
    let i = Region(Initializes, "dst", "prefix", "prefix+1");
    let run = |clauses: &[Clause]| {
        serde_json::to_value(
            inspect_signature(
                &sig,
                &["E"],
                &[
                    Block(Success, "prefix < len(dst)", clauses),
                    Block(Success, "prefix >= len(dst)", &[]),
                    Block(Error("E"), "True", &[]),
                ],
            )
            .unwrap(),
        )
        .unwrap()
    };
    let ir = run(&[w, i]);
    assert_eq!(ir, run(&[i, w]));
    let clauses = ir["canonical_rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["clauses"].as_array().unwrap().len() == 2)
        .unwrap();
    assert!(clauses["clauses"][0][1][1].is_object());
    assert_eq!(
        inspect_signature(&sig, &[], &[Block(Success, "True", &[w, w])])
            .unwrap_err()
            .code,
        "ValidationFailed"
    );
    assert_eq!(
        inspect_signature(&sig, &[], &[Block(Success, "True", &[Owner(Consume, &["byte"])])])
            .unwrap_err()
            .code,
        "UnsupportedProfile"
    );
}

#[test]
fn signature_slots_survive_projection_and_outcome_scoping() {
    let (sig, _) = append_declaration();
    let scope = Scope::from_signature(&sig).unwrap();
    let pure = parameters(&sig, ParameterContext::PureMatch).unwrap();
    for entries in [&scope.entries, &pure] {
        assert_eq!(entries.slice("dst"), Some((0, true)));
        assert_eq!(entries.scalar("dst"), None);
        assert_eq!(entries.scalar("prefix"), Some((Origin::Parameter(1), Sort::Int)));
        assert_eq!(entries.scalar("byte"), Some((Origin::Parameter(2), Sort::Int)));
        assert_eq!(entries.scalar("result"), None);
    }
    let value = scope.symbols(Success);
    assert_eq!(value.scalar("result"), Some((Origin::Result, Sort::Int)));
    assert_eq!(scope.symbols(Error("E")).scalar("result"), None);
    assert!(matches!(
        scope.expression(&value, "len(dst)", Sort::Int),
        Ok(Term::EntryLength(_, 0))
    ));
    assert!(scope.expression(&value, "len(byte)", Sort::Int).is_err());

    let mut historical = sig.clone();
    historical["parameters"][0]["type"] = json!("ByteSlice");
    assert!(matches!(Scope::from_signature(&historical), Err(Unsupported)));
    let pure = parameters(&historical, ParameterContext::PureMatch).unwrap();
    assert_eq!(pure.slice("dst"), Some((0, false)));

    for name in ["dst", "quotient", "result"] {
        let mut bad = sig.clone();
        bad["parameters"][1]["name"] = json!(name);
        for context in [ParameterContext::Effect, ParameterContext::PureMatch] {
            assert!(matches!(parameters(&bad, context), Err(Invalid)));
        }
    }
}
