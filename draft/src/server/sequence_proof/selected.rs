//! Local render cache for provider-dependent sequence queries. Resolution,
//! boundary checks and evidence attachment stay outside this module.
use super::*;
use crate::{native, proof_derivations::Derivations, run_timing};
use llmlang_spg::canonical_ast::dispatch::assurance::ConditionInput;

pub(super) type Cache = Derivations<String>;

#[derive(serde::Serialize)]
pub(super) enum Renderer<'a> {
    Dispatch(ConditionInput<'a>),
    Join {
        source: &'a str,
        values: &'a str,
        separator: &'a str,
        named: bool,
    },
    Copy {
        source: &'a str,
        value: &'a str,
        other: Option<&'a str>,
    },
    Utf8 {
        append: bool,
    },
    CString(crate::c_string_proof::Conversion),
    Diagnostic {
        source: &'a str,
        input: &'a str,
    },
}

impl Renderer<'_> {
    fn render(&self) -> Result<String> {
        match self {
            Self::Dispatch(input) => input.render().map_err(crate::validation),
            Self::Join {
                source,
                values,
                separator,
                named,
            } => byte_join_conditions(source, values, separator, *named),
            Self::Copy {
                source,
                value,
                other,
            } => text_copy_conditions(source, value, *other),
            Self::Utf8 { append } => Ok(checked_utf8_copy_query(*append)),
            Self::CString(conversion) => Ok(conversion.conditions()),
            Self::Diagnostic { source, input } => {
                crate::errno_framing_proof::conditions(source, input)
            }
        }
    }
}

// Read only the selected binding, never the whole catalog or an imported
// obligation. Preserve version provenance on scoped native edges. The
// diagnostic reads the nominal digit declaration through its return type.
fn binding_input(
    package: &Package,
    catalog: &native::Catalog,
    name: &str,
    portable: bool,
) -> Result<String> {
    let binding = native::interface_call(name, catalog)?;
    let (scope, id) = binding.select(native::LINUX_X86_64, &package.tables["functions"])?;
    let row = &package.tables["functions"][id];
    let signature = package
        .function_signature(row)
        .map_err(crate::validation)?
        .typed;
    let declaration = signature["result"]["struct_impl_hash"]
        .as_str()
        .map(|pin| {
            package.tables["structures"]
                .get(pin)
                .ok_or_else(unsupported)
        })
        .transpose()?;
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(unsupported)?;
    let contract = package.tables["contracts"]
        .get(provided)
        .ok_or_else(unsupported)?;
    let rules = package.tables["contract_rules"]
        .iter()
        .filter(|(_, rule)| rule["contract_hash"] == provided)
        .collect::<Vec<_>>();
    // ADR-069. A portable interface caller uses only the exact public
    // requirement. Every supported resolver above already checked equality
    // with the provider contract. Its body proof is discharged separately.
    // Keep scope changes distinct and preserve every direct pin in the AST.
    let scoped = (!portable || scope != ("", "")).then_some((&binding.pin.version_hash, id, row));
    crate::hash(&(
        name,
        &binding.pin.name,
        &binding.pin.interface_hash,
        &binding.pin.required_contract_hash,
        scope,
        scoped,
        signature,
        declaration,
        contract,
        rules,
    ))
}

pub(super) fn conditions(
    cache: &Cache,
    package: &Package,
    implementation: &str,
    signature: &Value,
    rule: &Value,
    trap: Option<&Value>,
    bindings: Option<(&native::Catalog, &[&str])>,
    renderer: Renderer<'_>,
) -> Result<String> {
    run_timing::measure("generator", "request provider conditions", || {
        let generate = || {
            run_timing::measure("generator", "derive provider conditions", || {
                renderer.render()
            })
        };
        let row = &package.tables["functions"][implementation];
        let portable = matches!(llmlang_spg::target_scope(row), Ok(("", "")));
        let providers = match bindings {
            Some((catalog, names)) => {
                let resolved = names
                    .iter()
                    .map(|name| binding_input(package, catalog, name, portable))
                    .collect::<Result<Vec<_>>>();
                // A projection failure cannot grant admission or make a new
                // eligibility rule. Fall back to the original renderer.
                let Ok(inputs) = resolved else {
                    return generate();
                };
                inputs
            }
            None => Vec::new(), // dispatch carries its own exact direct rows
        };
        let Some(contract) = row["provided_contract_hash"]
            .as_str()
            .and_then(|id| package.tables["contracts"].get(id))
        else {
            return generate();
        };
        let key = crate::hash(&(
            "llmlang-selected-sequence-conditions/v1",
            &package.manifest.language_version,
            &package.manifest.language_component_registry_digest,
            native::LINUX_X86_64,
            implementation,
            row,
            signature,
            contract,
            rule,
            trap,
            providers,
            &renderer,
        ))?;
        Ok(cache.get_or_restore(key, generate)?.as_ref().clone())
    })
}
