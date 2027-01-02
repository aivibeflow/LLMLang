//! Compute the exact identity required at a call site in the current language.
//! Only complete, unqualified, single postconditions (or the empty set) match.
use super::{contract_identity, local_interface, rule_identity};
use crate::{decimal_write, validation, Package, Result};
use serde_json::{json, Value};

pub(crate) fn empty(package: &Package) -> Result<String> {
    contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )
}

pub(crate) fn ensures(package: &Package, predicate: &str) -> Result<String> {
    let rule = rule_identity(&json!({"kind":"ensures","predicate":predicate}))?;
    contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::once(&rule),
    )
}

pub(crate) fn parameters<const N: usize>(typed: &Value) -> Result<[&str; N]> {
    let invalid = || validation("expected named parameters for the required contract");
    let parameters = typed["parameters"].as_array().ok_or_else(invalid)?;
    let mut names = [""; N];
    if parameters.len() != N {
        return Err(invalid());
    }
    for (slot, parameter) in names.iter_mut().zip(parameters) {
        *slot = parameter["name"].as_str().ok_or_else(invalid)?;
    }
    Ok(names)
}

/// Authenticate the binding, signature, contract and full rule set before
/// deriving the required predicate from the selected implementation's types.
pub(crate) fn local<'a>(
    package: &'a Package,
    authored: &str,
    predicate: impl FnOnce(&Value) -> Result<String>,
) -> Result<&'a Value> {
    let missing = || validation(format!("missing exact {authored} binding"));
    let (_, interface) = local_interface(package, authored)?.ok_or_else(missing)?;
    let retained = interface["name"].as_str().ok_or_else(missing)?;
    let contract = interface["public_contract_hash"]
        .as_str()
        .ok_or_else(missing)?;
    let row = decimal_write::provider(package, retained, contract)?;
    let typed = package.function_signature(row).map_err(validation)?.typed;
    if ensures(package, &predicate(&typed)?)? != contract {
        return Err(validation(format!(
            "changed exact {authored} provider contract or scope"
        )));
    }
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_postcondition_binds_parameter_order_full_rule_set_and_language() {
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        });
        let signature = json!({"parameters":[{"name":"dst"},{"name":"src"}]});
        let [out, input] = parameters(&signature).unwrap();
        assert!(parameters::<1>(&signature).is_err());
        let predicate = format!("appends_bytes_within_capacity({out}, {input})");
        let rule = json!({"kind":"ensures","predicate":predicate});
        let stored = crate::changes::apply("test", &mut package, &mut Default::default(), json!([
            {"op":"put_contract","id":"single","rules":[rule]},
            {"op":"put_contract","id":"extra","rules":[rule,{"kind":"requires","predicate":"true"}]},
            {"op":"put_contract","id":"none","rules":[]}
        ]), |_| Ok(Vec::new())).unwrap().identities;
        let actual = ensures(&package, &predicate).unwrap();
        assert_eq!(actual, stored["single"]);
        assert_ne!(actual, stored["extra"]);
        assert_eq!(empty(&package).unwrap(), stored["none"]);
        assert_ne!(
            actual,
            ensures(&package, "appends_bytes_within_capacity(src, dst)").unwrap()
        );
        package.manifest.language_version.push_str("-next");
        assert_ne!(actual, ensures(&package, &predicate).unwrap());
    }
}
