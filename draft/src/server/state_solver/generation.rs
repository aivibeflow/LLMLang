//! Pure state query data only. All receipt, solver, witness and certificate
//! handling belongs to the evaluator and still runs on the current request.
use super::*;
use crate::{record_result::Cache as Queries, run_timing};
use std::sync::Arc;

pub(super) struct Inputs<'a> {
    pub queries: &'a Queries,
    pub structures: &'a Value,
    pub manifest: &'a Value,
}

pub(super) fn get(
    inputs: &Inputs,
    kind: &str,
    job: &Value,
    render: impl FnOnce() -> Result<Material>,
) -> Result<Arc<Material>> {
    run_timing::measure("generator", "request state conditions", || {
        // Scope follows the checked job, including revisions, exact word
        // geometry, enum declarations, declared boundaries and cleanup pins.
        // Never add the machine running the verifier as a portable premise.
        let key = crate::hash(&(
            "llmlang-record-state-conditions/v1",
            kind,
            &inputs.manifest["language_version"],
            &inputs.manifest["language_component_registry_digest"],
            job,
            structure_dependencies(job, inputs.structures)?,
        ))?;
        inputs.queries.get_or_restore(key, || {
            run_timing::measure("generator", "derive state conditions", render)
        })
    })
}

type Symbols = BTreeMap<String, String>;
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Construction {
    pub(super) script: String,
    pub(super) values: Symbols,
    pub(super) arguments: Symbols,
    pub(super) before: Option<Symbols>,
    pub(super) input_premise: Option<String>,
    pub(super) sites: Vec<(String, Symbols)>,
    pub(super) arithmetic: Vec<String>,
    pub(super) boolean_fields: BTreeSet<String>,
    pub(super) predicates: Vec<String>,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Compatibility {
    pub(super) script: String,
    pub(super) fields: Vec<((String, Vec<String>), String)>,
}

pub(super) fn compatibility(
    job: &Value,
    structures: &Value,
    rules: &[Value],
) -> Result<Compatibility> {
    let roles = list(&job["signature"]["roles"])?;
    let mut fields = BTreeMap::new();
    let mut script = String::new();
    for (index, rule) in rules.iter().enumerate() {
        let predicate = term(&rule["predicate"], &mut |operand| {
            let role = text(&operand["role"])?;
            let path = list(&operand["path"])?
                .iter()
                .map(|part| Ok(text(part)?.to_owned()))
                .collect::<Result<Vec<_>>>()?;
            let key = (role.to_owned(), path);
            if let Some(name) = fields.get(&key) {
                return Ok(String::clone(name));
            }
            let signature = roles
                .iter()
                .find(|entry| entry["name"] == role)
                .ok_or_else(|| invalid("unknown state role"))?;
            let kind = field_type(&signature["shape"], &key.1, structures)?;
            let name = record_variable(job, &mut script, format!("field_{}", fields.len()), kind)?;
            fields.insert(key, name.clone());
            Ok(name)
        })?;
        writeln!(script, "(assert (! {predicate} :named rule_{index}))").unwrap();
    }
    Ok(Compatibility {
        script,
        fields: fields.into_iter().collect(),
    })
}

pub(super) fn construction(job: &Value) -> Result<Construction> {
    let construction = &job["construction"];
    let mut script = String::new();
    let arguments = arguments(&mut script, &construction["parameters"])?;
    if let Some(source) = job.get("projected_input") {
        for rule in list(&source["rules"])? {
            let name = text(if source.get("sources").is_some() { &rule["argument_name"] } else { &source["name"] })?;
            let invariant = term(&rule["predicate"], &mut |operand| {
                let path = list(&rule["component_path"])?.iter().chain(list(&operand["path"])?)
                    .map(text).collect::<Result<Vec<_>>>()?;
                value_at(&arguments, &format!("{name}.{}", path.join(".")))
            })?;
            writeln!(script, "(assert {invariant})").unwrap();
        }
    }
    let input_premise = job.get("projected_input").map(|_| script.clone());
    let fields = &construction["fields"];
    let field_arguments = obj(&construction["field_arguments"])?;
    let joined = construction.get("component_inputs").is_some();
    let mut arithmetic = Vec::new();
    let mut values = if joined {
        components::values(&mut script, job, &mut arithmetic, &arguments)?
    } else {
        obj(fields)?.iter().map(|(field, value)| Ok((field.clone(), constant(value)?)))
            .collect::<Result<BTreeMap<_, _>>>()?
    };
    for (field, argument) in field_arguments {
        values.insert(field.clone(), value_at(&arguments, text(argument)?)?);
    }
    let mut sites = Vec::new();
    let mut boolean_fields = BTreeSet::new();
    if let Some(body) = construction.get("record_expression") {
        let inputs = list(&construction["ordered_inputs"])?.iter()
            .map(|name| value_at(&arguments, text(name)?)).collect::<Result<Vec<_>>>()?;
        let model = crate::record_values::Model::build(&serde_json::from_value(body.clone())?, inputs, None)?;
        script.push_str(&model.script);
        boolean_fields = model.boolean_fields();
        values = model.result;
        sites = model.sites;
        arithmetic.extend(model.arithmetic);
    }
    // Bind the premise in the checked formula itself. Even when two
    // revisions have identical projected fields, their assumptions differ.
    let premise = if let Some(enums) = job.get("record_enums") {
        Some(json!(["enum-record-construction/v1", enums, job["record_words"], Value::Null,
            job["struct_impl_hash"], job["contract_hash"], job["layout_hash"],
            job["root_layout_hash"], construction["component_path"]]))
    } else if let Some(words) = job.get("record_words") {
        // A checked certificate keys the formula itself, independently of
        // whole-job caching. Keep the selected word inputs in that key.
        Some(json!(["word-record-construction/v1", words, Value::Null,
            job["struct_impl_hash"], job["contract_hash"], job["layout_hash"],
            job["root_layout_hash"], construction["component_path"]]))
    } else if construction.get("component_path").is_some()
        && construction["parameters"] == json!({}) && can_certify_construction(job)
    {
        // Identical siblings can have equal values and identical component
        // declarations. Bind the selected occurrence in the checked wire.
        Some(json!(["closed-component-construction/v1", job["implementation_hash"],
            job["struct_impl_hash"], job["contract_hash"], job["type_hash"], job["layout_hash"],
            construction["root_struct_impl_hash"], job["root_type_hash"], job["root_layout_hash"],
            construction["component_path"]]))
    } else {
        (job.get("type_hash").is_some() && construction["parameters"] == json!({})
            && field_arguments.is_empty() && can_certify_construction(job))
            .then(|| json!(["closed-record-construction/v1", job["implementation_hash"],
                job["struct_impl_hash"], job["contract_hash"], job["type_hash"], job["layout_hash"]]))
    };
    if let Some(premise) = premise {
        let subject = digest(premise)?;
        for (index, (field, value)) in values.iter_mut().enumerate() {
            let symbol = format!("slot_{subject}_{index}");
            let sort = if fields[field].is_boolean() { "Bool" } else { "Int" };
            writeln!(script, "(declare-const {symbol} {sort})\n(assert (= {symbol} {value}))").unwrap();
            *value = symbol;
        }
    }
    let staged_write = job.get("staged_write");
    let observation = job.get("observation");
    let mutation = staged_write.filter(|_| observation.is_none());
    let before = mutation
        .map(|write| {
            obj(&write["before"])?
                .iter()
                .map(|(field, value)| Ok((field.clone(), constant(value)?)))
                .collect::<Result<BTreeMap<_, _>>>()
        })
        .transpose()?;
    let mut predicates = Vec::new();
    let scoped = construction.get("component_path");
    for rule in list(&job["rules"])?.iter().filter(|rule| {
        rule["kind"] == "invariant" || mutation.is_some() && rule["kind"] == "transition"
    }) {
        let transition_before = before.as_ref().filter(|_| rule["kind"] == "transition");
        let predicate = term(&rule["predicate"], &mut |operand| {
            let state = match operand["state"].as_str() {
                Some("before") => transition_before
                    .ok_or_else(|| invalid("missing concrete transition entry state"))?,
                _ => &values,
            };
            if scoped.is_some() {
                let path = list(&operand["path"])?
                    .iter()
                    .map(text)
                    .collect::<Result<Vec<_>>>()?;
                value_at(state, &path.join("."))
            } else {
                value_at(state, first_field(operand)?)
            }
        })?;
        predicates.push(predicate);
    }
    Ok(Construction {
        script,
        arguments,
        values,
        before,
        predicates, input_premise, sites, arithmetic, boolean_fields,
    })
}
