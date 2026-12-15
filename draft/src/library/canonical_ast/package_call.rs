//! The U018 comparison recognizes two concrete uses of the ordinary
//! stdlib generics. The reference pins the original declaration. Only
//! the caller carries the instance and its argument adaptations.
use super::{
    invalid, role_compatible, ArgumentRole, BodyType, BorrowRole, OwnerBorrow, OwnerKind, PackageCall, Result,
    ScalarCallSignature, ScalarType,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Keep the existing scalar signature encoding byte-for-byte. In the
/// specialized form no role is implicit, even on an already shared slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum PackageCallSignature {
    Scalar(ScalarCallSignature),
    Specialized {
        type_arguments: [ScalarType; 1],
        parameters: Vec<BodyType>,
        argument_roles: Vec<ArgumentRole>,
        result: BodyType,
    },
}

impl PackageCallSignature {
    /// Derive the closed U8 instance from an already resolved requirement.
    /// Authorization of the slot and the selected provider stays with the
    /// caller's catalog. Neither the version nor its implementation is a
    /// field of the instance.
    pub fn byte_vector(reference: &PackageCall) -> Result<Self> {
        reference.validate()?;
        if reference.package_slot != "stdlib"
            || reference.required_interface_hash
                != crate::semantic_identity::interface_hash(
                    &reference.qualified_interface,
                    &reference.required_contract_hash,
                    &reference.function_signature_hash,
                )?
        {
            return Err(invalid("inconsistent byte vector package requirement"));
        }
        let byte = Box::new(BodyType::Scalar(ScalarType::U8));
        let sequence = BodyType::Sequence {
            role: BorrowRole::Shared,
            element: byte.clone(),
        };
        let vector = |borrow| BodyType::Owner {
            element: byte.clone(),
            kind: OwnerKind::Vector,
            borrow,
        };
        let (declaration, parameters, argument_roles, result) = match reference.qualified_interface.as_str() {
            "stdlib.to_vec" => (
                "<T>(value: CloneSequence<T>) -> Vector<T>",
                vec![sequence],
                vec![ArgumentRole::Shared],
                vector(OwnerBorrow::Owned),
            ),
            "stdlib.extend_from_slice" => (
                "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit",
                vec![vector(OwnerBorrow::Exclusive), sequence],
                vec![ArgumentRole::Exclusive, ArgumentRole::Shared],
                BodyType::Unit,
            ),
            _ => return Err(invalid("unsupported byte vector package interface")),
        };
        // Only the callable-effects edition of these declarations has an
        // independent historical comparison. Check the full original text,
        // including generic bounds, against its edition-specific hash.
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        crate::resolve_function_signature(&manifest, &reference.function_signature_hash, declaration)?;
        Ok(Self::Specialized {
            type_arguments: [ScalarType::U8],
            parameters,
            argument_roles,
            result,
        })
    }

    pub(super) fn check_instance(&self, reference: &PackageCall, actual: &[BodyType]) -> Result<BodyType> {
        let Self::Specialized {
            parameters,
            argument_roles,
            result,
            ..
        } = self
        else {
            return Err(invalid("expected a package call specialization"));
        };
        if *self != Self::byte_vector(reference)? || actual.len() != parameters.len() {
            return Err(invalid("inconsistent byte vector specialization"));
        }
        // Limit this comparison to a full shared slice and an owned vector
        // in the exclusive receiver position. Do not infer a move or allow
        // an alias of the receiver to serve as the shared source.
        for ((parameter, role), argument) in parameters.iter().zip(argument_roles).zip(actual) {
            if !role_compatible(parameter, argument, *role)
                || !matches!(
                    (role, argument),
                    (
                        ArgumentRole::Shared,
                        BodyType::Sequence {
                            role: BorrowRole::Shared,
                            ..
                        }
                    ) | (
                        ArgumentRole::Exclusive,
                        BodyType::Owner {
                            borrow: OwnerBorrow::Owned,
                            ..
                        }
                    )
                )
            {
                return Err(invalid("invalid byte vector argument or borrow"));
            }
        }
        Ok(result.clone())
    }
}

/// Comparison support must not silently admit a body into a unified
/// package before specialization, ownership and proof lowering are ready.
/// Called only on a strictly decoded and revalidated canonical body.
pub(crate) fn contains_specialization(value: &Value) -> bool {
    match value {
        Value::Object(fields) => {
            (value["kind"] == "package_call" && value["signature"].get("type_arguments").is_some())
                || fields.values().any(contains_specialization)
        }
        Value::Array(items) => items.iter().any(contains_specialization),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic_identity::{body_hash, interface_hash, SemanticFunction};
    use serde_json::json;

    fn clone_body() -> Value {
        let pin = "e4cba34dc9aac60b92da6b8798ad5d8a28b66dd19335857acf4d2ed1a7d1147f";
        let contract = "77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f";
        json!({"encoding_version":1,"body":{
            "parameters":["Sequence<U8>"], "result":"Vector<U8>",
            "statements":[{"kind":"return","value":{
                "kind":"package_call",
                "reference":{
                    "package_slot":"stdlib", "qualified_interface":"stdlib.to_vec",
                    "required_interface_hash":interface_hash("stdlib.to_vec",contract,pin).unwrap(),
                    "required_contract_hash":contract, "function_signature_hash":pin,
                },
                "signature":{
                    "type_arguments":["u8"], "parameters":["Sequence<U8>"],
                    "argument_roles":["shared"], "result":"Vector<U8>",
                },
                "arguments":[{"kind":"binding","id":0}],
            }}],
        }})
    }

    #[test]
    fn byte_vector_instance_checks_generic_pin_role_input_and_owned_result() {
        let ast = clone_body();
        body_hash(&ast).unwrap();
        for (field, value) in [
            ("type_arguments", json!(["u16"])),
            ("argument_roles", json!([])),
            ("argument_roles", json!(["value"])),
            ("argument_roles", json!(["exclusive"])),
            ("parameters", json!(["MutSequence<U8>"])),
            ("result", json!("&Vector<U8>")),
            ("result", json!("Allocation<U8>")),
            ("impl_hash", json!("12".repeat(32))),
        ] {
            let mut changed = ast.clone();
            changed["body"]["statements"][0]["value"]["signature"][field] = value;
            assert!(body_hash(&changed).is_err(), "{field}");
        }
        for field in [
            "required_contract_hash",
            "required_interface_hash",
            "function_signature_hash",
            "version_hash",
        ] {
            let mut changed = ast.clone();
            changed["body"]["statements"][0]["value"]["reference"][field] = json!("cd".repeat(32));
            assert!(body_hash(&changed).is_err(), "{field}");
        }
        let mut changed = ast.clone();
        let reference = &mut changed["body"]["statements"][0]["value"]["reference"];
        let fake = "ef".repeat(32);
        let contract = reference["required_contract_hash"].as_str().unwrap();
        reference["required_interface_hash"] = json!(interface_hash("stdlib.to_vec", contract, &fake).unwrap());
        reference["function_signature_hash"] = json!(fake);
        assert!(
            body_hash(&changed).is_err(),
            "self-consistent interface with another declaration"
        );
        let mut changed = ast.clone();
        changed["body"]["parameters"][0] = json!("Sequence<U16>");
        assert!(body_hash(&changed).is_err());
        changed["body"]["parameters"][0] = json!("u8");
        changed["body"]["result"] = json!("u8");
        changed["body"]["statements"][0]["value"]["signature"] = json!({"parameters":["u8"],"result":"u8"});
        assert!(
            body_hash(&changed).is_err(),
            "scalar substitution of the generic signature"
        );
    }

    #[test]
    fn comparison_does_not_admit_specialization_into_a_unified_package() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let f = SemanticFunction::new(&"ab".repeat(32), clone_body(), &"cd".repeat(32), "", "").unwrap();
        let row = serde_json::to_value(&f).unwrap();
        for published in [false, true] {
            let error = crate::check_semantic_record(
                crate::WireProfile::Unified,
                &manifest,
                "functions",
                &f.impl_hash,
                &row,
                published,
            )
            .unwrap_err();
            assert!(error
                .to_string()
                .contains("specialized package calls are comparison-only"));
        }
    }
}
