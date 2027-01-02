//! Canonical state contract declarations and predicate type checking.
mod startup;
#[cfg(test)]
mod feature_tests;
pub use startup::StaticConstruction;

use super::{
    invalid,
    structure::{self, Declaration, MemberType},
    Graph, Package, Result, Row,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Logical state declarations are independent of their record storage layouts.
pub fn supports_declarations(version: &str) -> bool {
    matches!(version, super::CALLABLE_EFFECTS_LANGUAGE_VERSION | super::EXACT_LAYOUTS_LANGUAGE_VERSION)
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Structure,
    Domain,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Compatibility {
    #[default]
    Static,
    Runtime,
    Disabled,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Signature {
    roles: Vec<Role>,
    #[serde(default)]
    compatibility: Compatibility,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Role {
    name: String,
    shape: Shape,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(untagged, deny_unknown_fields)]
enum Shape {
    View { fields: Vec<Field> },
    Exact { struct_impl_hash: String },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Field {
    path: Vec<String>,
    #[serde(rename = "type")]
    kind: MemberType,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum RuleKind {
    Invariant,
    Transition,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Boundary {
    Write,
    OperationExit,
    TransactionCommit,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Current,
    Before,
    After,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Rule(Clause);

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Clause {
    Invariant { check_boundary: Boundary, predicate: Predicate },
    Transition { check_boundary: Boundary, predicate: Predicate },
    OnlyFeatures { allowed_features: Vec<String> },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Predicate {
    Bool {
        value: bool,
    },
    Int {
        value: i64,
    },
    Field {
        role: String,
        path: Vec<String>,
        state: State,
    },
    Not {
        operand: Box<Self>,
    },
    Binary {
        operator: Operator,
        left: Box<Self>,
        right: Box<Self>,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Operator {
    And,
    Or,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Sort {
    Enum(String),
    Bool,
    Int,
}

type Resolve<'a> = dyn Fn(&str) -> Result<Declaration> + 'a;

fn member_type(declaration: &Declaration, name: &str) -> Option<MemberType> {
    if let Some(parent) = declaration.parents.iter().find(|parent| parent.name == name) {
        return Some(MemberType::Structure { struct_impl_hash: parent.struct_impl_hash.clone() });
    }
    declaration.fields.iter().find(|field| field.name == name).map(|field| field.kind.clone())
}

fn path_type(
    resolve: &Resolve<'_>,
    mut declaration: Declaration,
    path: &[String],
) -> Result<MemberType> {
    for (index, member) in path.iter().enumerate() {
        let kind = member_type(&declaration, member)
            .ok_or_else(|| invalid(format!("unknown state field path {}", path.join("."))))?;
        if index + 1 == path.len() {
            return Ok(kind);
        }
        let MemberType::Structure { struct_impl_hash } = kind else {
            return Err(invalid(format!(
                "state field path crosses a scalar: {}",
                path.join(".")
            )));
        };
        declaration = resolve(&struct_impl_hash)?;
    }
    Err(invalid("state field path must be nonempty"))
}

impl Signature {
    fn validate(&self, kind: Kind, resolve: &Resolve<'_>, unified: bool) -> Result<()> {
        let kind_is_structure = kind == Kind::Structure;
        if self.roles.is_empty()
            || (kind == Kind::Structure
                && (self.roles.len() != 1
                    || self.roles[0].name != "self"
                    || !matches!(self.roles[0].shape, Shape::View { .. })))
        {
            return Err(invalid(
                "state contract requires named roles and a sole self view for a structure",
            ));
        }
        let mut names = BTreeSet::new();
        for role in &self.roles {
            if !structure::identifier(&role.name) || !names.insert(&role.name) {
                return Err(invalid(format!(
                    "invalid or duplicate state role {}",
                    role.name
                )));
            }
            match &role.shape {
                Shape::Exact { struct_impl_hash } => {
                    resolve(struct_impl_hash)?;
                }
                Shape::View { fields } => {
                    let mut paths = BTreeSet::new();
                    for field in fields {
                        if field.path.is_empty()
                            || !field
                                .path
                                .iter()
                                .all(|member| structure::identifier(member))
                            || !paths.insert(&field.path)
                        {
                            return Err(invalid("invalid or duplicate state view field path"));
                        }
                        match &field.kind {
                            MemberType::Structure { struct_impl_hash } => {
                                resolve(struct_impl_hash)?;
                            }
                            MemberType::Scalar(kind) if super::c_scalar_type(kind).is_some()
                                || (unified && kind_is_structure && matches!(kind.as_str(), "IWord" | "UWord")) => {}
                            MemberType::Scalar(kind) => {
                                return Err(invalid(format!("unsupported state field type {kind}")))
                            }
                            MemberType::FixedArray { .. } => {
                                return Err(invalid("fixed array fields are unsupported in state contracts"));
                            }
                            MemberType::Constant { constant_hash } if unified && kind_is_structure => {
                                super::check_hash(constant_hash)?;
                            }
                            MemberType::Constant { .. } => return Err(invalid("enum fields require unified structure views")),
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn check_enums(&self, mut resolve: impl FnMut(&str) -> Result<Value>) -> Result<()> {
        for role in &self.roles {
            let Shape::View {fields} = &role.shape else { continue };
            for field in fields {
                if let MemberType::Constant {constant_hash} = &field.kind {
                    let row = resolve(constant_hash)?;
                    super::structure_layout::unit_enum_geometry(constant_hash, &row)?;
                    if row["canonical_declaration"]["copy_policy"] != "copyable" {
                        return Err(invalid("state enum fields must be copyable"));
                    }
                }
            }
        }
        Ok(())
    }

    fn field_type(&self, role: &str, path: &[String], resolve: &Resolve<'_>) -> Result<MemberType> {
        let role = self
            .roles
            .iter()
            .find(|candidate| candidate.name == role)
            .ok_or_else(|| invalid(format!("unknown state role {role}")))?;
        match &role.shape {
            Shape::Exact { struct_impl_hash } => {
                path_type(resolve, resolve(struct_impl_hash)?, path)
            }
            Shape::View { fields } => fields
                .iter()
                .find(|field| field.path == path)
                .map(|field| field.kind.clone())
                .ok_or_else(|| invalid(format!("unknown state view field {}", path.join(".")))),
        }
    }

    pub(crate) fn check_self(
        &self,
        declaration: &Declaration,
        resolve: &Resolve<'_>,
    ) -> Result<()> {
        let [Role {
            name,
            shape: Shape::View { fields },
        }] = self.roles.as_slice()
        else {
            return Err(invalid("structure contract requires a self view"));
        };
        if name != "self" {
            return Err(invalid("structure contract requires a self view"));
        }
        for field in fields {
            if path_type(resolve, declaration.clone(), &field.path)? != field.kind {
                return Err(invalid(format!(
                    "structure contract self view type mismatch at {}",
                    field.path.join(".")
                )));
            }
        }
        Ok(())
    }
}

impl Predicate {
    fn sort(&self, signature: &Signature, rule: RuleKind, resolve: &Resolve<'_>) -> Result<Sort> {
        Ok(match self {
            Self::Bool { .. } => Sort::Bool,
            Self::Int { .. } => Sort::Int,
            Self::Field { role, path, state } => {
                if (rule == RuleKind::Invariant) != (*state == State::Current) {
                    return Err(invalid(
                        "invariants read current state and transitions read before or after state",
                    ));
                }
                match signature.field_type(role, path, resolve)? {
                    MemberType::Scalar(kind) if kind == "Bool" => Sort::Bool,
                    MemberType::Constant {constant_hash} if signature.roles.iter().any(|r|
                        r.name == *role && matches!(r.shape,Shape::View {..})) => Sort::Enum(constant_hash),
                    MemberType::Scalar(kind) if super::scalar_integer_kind(&kind).is_some() || matches!(kind.as_str(),"IWord"|"UWord") => {
                        Sort::Int
                    }
                    _ => {
                        return Err(invalid(
                            "state predicates can read Boolean and integer fields",
                        ))
                    }
                }
            }
            Self::Not { operand } if operand.sort(signature, rule, resolve)? == Sort::Bool => {
                Sort::Bool
            }
            Self::Not { .. } => return Err(invalid("state predicate not requires a Boolean")),
            Self::Binary {
                operator,
                left,
                right,
            } => {
                let left = left.sort(signature, rule, resolve)?;
                let right = right.sort(signature, rule, resolve)?;
                match (operator, left, right) {
                    (Operator::Eq | Operator::Ne, left, right) if left == right => Sort::Bool,
                    (Operator::And | Operator::Or, Sort::Bool, Sort::Bool)
                    | (
                        Operator::Lt | Operator::Le | Operator::Gt | Operator::Ge,
                        Sort::Int,
                        Sort::Int,
                    ) => Sort::Bool,
                    (Operator::Add | Operator::Sub, Sort::Int, Sort::Int) => Sort::Int,
                    _ => {
                        return Err(invalid(
                            "state predicate operator has incompatible operands",
                        ))
                    }
                }
            }
        })
    }
}

// Both authoring and graph admission use the existing state-rule hash domain.
// Only authoring normalizes order. Stored rows must already be canonical.
fn canonical_rule(
    rule: &Rule,
    signature: &Signature,
    resolve: &Resolve<'_>,
    unified: bool,
    limited: &mut bool,
) -> Result<(String, Value)> {
    let predicate = match &rule.0 {
        Clause::Invariant { predicate, .. } => Some((RuleKind::Invariant, predicate)),
        Clause::Transition { predicate, .. } => Some((RuleKind::Transition, predicate)),
        Clause::OnlyFeatures { .. } => None,
    };
    if let Some((kind, predicate)) = predicate {
        if predicate.sort(signature, kind, resolve)? != Sort::Bool {
            return Err(invalid("state rule predicate must be Boolean"));
        }
    } else if std::mem::replace(limited, true) {
        return Err(invalid("duplicate only_features clause"));
    }
    let value = serde_json::to_value(rule)?;
    super::capabilities::check_rule(&value, unified)?;
    Ok((structure::hash("llmlang-state-rule/v1", &value)?, value))
}

fn contract_hash(
    kind: Kind,
    signature: &Signature,
    rules: impl Iterator<Item = impl AsRef<str>>,
) -> Result<String> {
    let rules: Vec<_> = rules.map(|rule| rule.as_ref().to_owned()).collect();
    structure::hash(
        "llmlang-state-contract/v1",
        &json!([kind, signature, rules]),
    )
}

impl Package {
    pub fn stage_state_contract(
        &mut self,
        kind: Kind,
        signature: &Signature,
        rules: &[Rule],
        dependencies: &[&super::Tables],
    ) -> Result<String> {
        if !supports_declarations(&self.manifest.language_version) {
            return Err(invalid(
                "state contracts require the callable-effects edition",
            ));
        }
        let resolve = |hash: &str| {
            let row = std::iter::once(&self.tables)
                .chain(dependencies.iter().copied())
                .find_map(|tables| tables.get("structures")?.get(hash))
                .ok_or_else(|| invalid(format!("missing state structure pin {hash}")))?;
            Ok(serde_json::from_value(
                row["canonical_declaration"].clone(),
            )?)
        };
        signature.validate(kind, &resolve, self.is_unified_profile())?;
        signature.check_enums(|pin| std::iter::once(&self.tables).chain(dependencies.iter().copied())
            .find_map(|tables| tables.get("constants")?.get(pin)).cloned()
            .ok_or_else(|| invalid("missing state enum declaration")))?;
        let mut canonical = BTreeMap::new();
        let mut limited = false;
        for rule in rules {
            let normalized;
            let rule = if let Clause::OnlyFeatures { allowed_features } = &rule.0 {
                let mut names = allowed_features.clone();
                names.sort();
                normalized = Rule(Clause::OnlyFeatures { allowed_features: names });
                &normalized
            } else {
                rule
            };
            let (hash, value) = canonical_rule(rule, signature, &resolve, self.is_unified_profile(), &mut limited)?;
            if canonical
                .insert(hash, value)
                .is_some()
            {
                return Err(invalid("duplicate state contract rule"));
            }
        }
        let hash = contract_hash(kind, signature, canonical.keys())?;
        self.tables
            .get_mut("contracts")
            .unwrap()
            .entry(hash.clone())
            .or_insert_with(|| {
                json!({
                    "contract_hash": hash, "contract_kind": kind, "state_signature": signature,
                    "user_request_texts": [], "review_records": [],
                })
            });
        for (rule_hash, mut row) in canonical {
            row["contract_hash"] = json!(hash);
            row["rule_hash"] = json!(rule_hash);
            self.tables
                .get_mut("contract_rules")
                .unwrap()
                .insert(format!("{hash}:{rule_hash}"), row);
        }
        Ok(hash)
    }
}

pub(crate) fn declaration(graph: &Graph, hash: &str) -> Result<Declaration> {
    let node = graph
        .get("structures", &[hash])
        .ok_or_else(|| invalid(format!("missing state structure pin {hash}")))?;
    let declaration = match &node.object().row {
        Row::Structure(row) => &row.canonical_declaration,
        Row::ExactStructure(row) => &row.canonical_declaration,
        _ => unreachable!(),
    };
    Ok(serde_json::from_value(declaration.clone())?)
}

/// Validate a typed managed handle against the exact declarations in the linked graph.
pub(crate) fn check_managed_role_mapping(graph: &Graph, handle: &super::ManagedReadType<'_>) -> Result<()> {
    let domain = graph.get("contracts", &[handle.domain])
        .ok_or_else(|| invalid(format!("missing managed domain pin {}", handle.domain)))?;
    let Row::Contract(contract) = &domain.object().row else { unreachable!() };
    if contract.contract_kind != "domain" {
        return Err(invalid("managed region reference requires a domain contract"));
    }
    let signature: Signature = serde_json::from_value(
        contract.state_signature.clone().unwrap_or(serde_json::Value::Null),
    )?;
    let record = declaration(graph, handle.record)?;
    for role in &signature.roles {
        let name = &role.name;
        let member = handle.mapping.get(name).and_then(serde_json::Value::as_str)
            .ok_or_else(|| invalid(format!("unmapped managed role {name}")))?;
        let Some(MemberType::Structure { struct_impl_hash }) = member_type(&record, member) else {
            return Err(invalid(format!("managed role {name} requires a record member")));
        };
        if !matches!(&role.shape, Shape::Exact { struct_impl_hash: expected } if expected == &struct_impl_hash) {
            return Err(invalid(format!("managed role {name} requires its exact record revision")));
        }
    }
    if handle.mapping.len() != signature.roles.len() {
        return Err(invalid("unknown managed region role"));
    }
    Ok(())
}

pub(crate) fn check_structure_attachment(
    graph: &Graph,
    hash: &str,
    record: &Declaration,
) -> Result<()> {
    let contract = graph.get("contracts", &[hash])
        .ok_or_else(|| invalid(format!("missing structure contract pin {hash}")))?;
    let Row::Contract(contract) = &contract.object().row else {
        unreachable!()
    };
    if contract.contract_kind != "structure" {
        return Err(invalid("structure attachment requires a structure contract"));
    }
    let signature: Signature = serde_json::from_value(
        contract.state_signature.clone().unwrap_or(serde_json::Value::Null),
    )?;
    signature.check_self(record, &|pin| declaration(graph, pin))
}

pub(crate) fn validate_graph(graph: &Graph, unified: bool) -> Result<()> {
    let resolve = |hash: &str| declaration(graph, hash);
    let mut rules = BTreeMap::<&str, Vec<&super::ContractRule>>::new();
    for node in graph.objects() {
        if let Row::ContractRule(row) = &node.object().row {
            rules.entry(&row.contract_hash).or_default().push(row);
        }
    }
    for node in graph.objects() {
        let Row::Contract(row) = &node.object().row else {
            continue;
        };
        let attached = rules.get(row.contract_hash.as_str()).into_iter().flatten();
        if row.contract_kind == "function" {
            if let Some(members) = rules.get(row.contract_hash.as_str()) {
                if members.iter().any(|rule| rule.kind == "function_case") {
                    crate::function_case::check_membership(members.iter().map(|rule| (
                        rule.kind.as_str(), rule.predicate.as_ref(), rule.error_label.as_deref(),
                    )))?;
                }
            }
            if attached
                .into_iter()
                .any(|rule| matches!(rule.kind.as_str(), "invariant" | "transition"))
            {
                return Err(invalid("state rule requires a state contract"));
            }
            continue;
        }
        let kind = serde_json::from_value(json!(row.contract_kind))?;
        let typed = row
            .state_signature
            .as_ref()
            .ok_or_else(|| invalid("missing state signature"))?;
        let signature: Signature = serde_json::from_value(typed.clone())?;
        if serde_json::to_value(&signature)? != *typed {
            return Err(invalid("state signature is not canonical"));
        }
        signature.validate(kind, &resolve, unified)?;
        signature.check_enums(|pin| {
            let node = graph.get("constants", &[pin]).ok_or_else(|| invalid("missing state enum"))?;
            let Row::Constant(row) = &node.object().row else { return Err(invalid("expected enum")) };
            Ok(json!({"name":row.name,"canonical_declaration":row.canonical_declaration}))
        })?;
        let mut hashes = BTreeSet::new();
        let mut limited = false;
        for rule in attached {
            if rule.error_label.is_some() {
                return Err(invalid("state rules cannot declare an error label"));
            }
            let mut payload = json!({"kind": rule.kind});
            if let Some(predicate) = &rule.predicate {
                payload["predicate"] = predicate.clone();
            }
            if let Some(boundary) = &rule.check_boundary {
                payload["check_boundary"] = boundary.clone();
            }
            if let Some(names) = &rule.allowed_features {
                payload["allowed_features"] = json!(names);
            }
            let typed: Rule = serde_json::from_value(payload)?;
            let (hash, _) = canonical_rule(&typed, &signature, &resolve, unified, &mut limited)?;
            if hash != rule.rule_hash {
                return Err(invalid(format!(
                    "invalid state rule identity {}",
                    rule.rule_hash
                )));
            }
            hashes.insert(hash);
        }
        if contract_hash(kind, &signature, hashes.iter())? != row.contract_hash {
            return Err(invalid(format!(
                "invalid state contract identity {}",
                row.contract_hash
            )));
        }
    }
    Ok(())
}

#[test]
fn word_views_require_unified_structure_contracts() -> Result<()> {
    let signature: Signature = serde_json::from_value(json!({
        "roles":[{"name":"self","shape":{"fields":[{"path":["size"],"type":"UWord"}]}}]
    }))?;
    let resolve = |_: &str| unreachable!();
    signature.validate(Kind::Structure, &resolve, true)?;
    assert!(signature.validate(Kind::Structure, &resolve, false).is_err());
    assert!(signature.validate(Kind::Domain, &resolve, true).is_err());
    Ok(())
}
