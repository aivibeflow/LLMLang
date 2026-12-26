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
    Instruction { instruction_signature: String },
    BoundedAppend { bounded_append: BoundedAppend },
    /// Positional buffer dependencies for the returning-call comparison.
    Dependent {
        dependent_parameters: Vec<BodyType>,
        result: ScalarType,
    },
    /// The scoped native operand adaptations of one returning comparison call.
    ScopedAbi {
        abi_operands: [AbiOperand; 7],
        result: ScalarType,
    },
    Specialized {
        type_arguments: [ScalarType; 1],
        parameters: Vec<BodyType>,
        argument_roles: Vec<ArgumentRole>,
        result: BodyType,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundedAppend { Bytes }

/// Interpret a call operand as a native word without exposing buffer addresses as values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AbiOperand {
    Word,
    SignExtendI32,
    ZeroExtendU16,
    ZeroExtendU32,
    CStringAddress,
    StatOutputAddress,
    BufferAddress { extent_operand: u8, role: BorrowRole },
}

impl PackageCallSignature {
    pub fn bounded_byte_append(reference: &PackageCall) -> Result<Self> {
        reference.validate()?;
        let name = "stdlib.append_bytes";
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let declaration = crate::resolve_function_signature(&manifest, &reference.function_signature_hash,
            r#"(output: "&mut Allocation<U8>", input: Sequence<U8>) -> Bool"#)?;
        if reference.package_slot != "stdlib" || reference.qualified_interface != name
            || reference.required_interface_hash != crate::semantic_identity::interface_hash(
                name, &reference.required_contract_hash, &reference.function_signature_hash)?
            || declaration.typed["result"] != "Bool"
        {
            return Err(invalid("inconsistent bounded byte append requirement"));
        }
        Ok(Self::BoundedAppend { bounded_append: BoundedAppend::Bytes })
    }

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
            "stdlib.push_value" => (
                "<T>(output: MutVector<T>, value: T) -> Unit",
                vec![vector(OwnerBorrow::Exclusive), BodyType::Scalar(ScalarType::U8)],
                vec![ArgumentRole::Exclusive, ArgumentRole::Value],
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
        if let Self::Instruction { instruction_signature } = self {
            let (parameters, result) = crate::named_function_text::instruction::shape(reference, instruction_signature)?;
            if parameters != actual { return Err(invalid("instruction operand types differ")); }
            return Ok(result);
        }
        if matches!(self, Self::BoundedAppend { .. }) {
            let owner = super::utf8_transfer::owner_type();
            if *self == Self::bounded_byte_append(reference)?
                && matches!(actual, [destination, source] if *destination == owner && super::direct_call::shared_bytes(source))
            {
                return Ok(BodyType::Scalar(ScalarType::Bool));
            }
            return Err(invalid("bounded byte append requires an owned allocation and shared byte slice"));
        }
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
        // Accept a shared slice or a U8 value, and an owned vector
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
                    ) | (ArgumentRole::Value, BodyType::Scalar(ScalarType::U8)) | (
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
            (value["kind"] == "package_call" && (value["signature"].get("type_arguments").is_some()
                || value["signature"].get("bounded_append").is_some()))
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
    fn shared_byte_strings_keep_the_exact_bytes_type_and_length() {
        let body = |bytes: &[u8]| {
            let mut ast = clone_body();
            ast["body"]["statements"][0]["value"]["arguments"][0] =
                json!({"kind":"byte_string", "length":bytes.len(), "bytes":bytes});
            ast
        };
        let all: Vec<u8> = (0..=255).collect();
        let whole = body(&all);
        let hash = body_hash(&whole).unwrap();
        assert_ne!(hash, body_hash(&body(&all[..255])).unwrap());
        assert_ne!(body_hash(&body(&all[..255])).unwrap(), body_hash(&body(&all[1..])).unwrap());
        assert_ne!(body_hash(&body(&[])).unwrap(), body_hash(&body(&[0])).unwrap());
        for (field, value) in [
            ("length", json!(255)),
            ("length", json!(257)),
            ("length", json!(-1)),
            ("bytes", json!(vec![256; 256])),
            ("bytes", json!(vec![-1; 256])),
            ("bytes", json!("00ff")),
            ("element", json!("i8")),
        ] {
            let mut forged = whole.clone();
            forged["body"]["statements"][0]["value"]["arguments"][0][field] = value;
            assert!(body_hash(&forged).is_err(), "{field}");
        }
        // The special adaptation cannot supply a return or a mutable receiver.
        let mut plain = whole.clone();
        plain["body"]["result"] = json!("Sequence<U8>");
        plain["body"]["statements"][0]["value"] = whole["body"]["statements"][0]["value"]["arguments"][0].clone();
        assert!(body_hash(&plain).is_err());
        let mut forged = whole.clone();
        let call = &mut forged["body"]["statements"][0]["value"];
        let pin = "1c868a1b9c782b1736a53640039707febbb1019c304390a71cac47c544fe0fb0";
        let contract = "c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c";
        let reference = PackageCall {
            package_slot: "stdlib".into(),
            qualified_interface: "stdlib.extend_from_slice".into(),
            required_interface_hash: interface_hash("stdlib.extend_from_slice", contract, pin).unwrap(),
            required_contract_hash: contract.into(),
            function_signature_hash: pin.into(),
        };
        call["reference"] = json!(reference);
        call["signature"] = json!(PackageCallSignature::byte_vector(&reference).unwrap());
        call["arguments"] = json!([call["arguments"][0], {"kind":"binding","id":0}]);
        forged["body"]["statements"][0]["kind"] = json!("discard");
        forged["body"]["result"] = json!("Sequence<U8>");
        forged["body"]["statements"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"return","value":{"kind":"binding","id":0}}));
        assert!(body_hash(&forged).unwrap_err().to_string().contains("invalid byte vector argument or borrow"));
    }

    #[test]
    fn indexed_vector_reads_require_the_original_clone() {
        let clone = clone_body()["body"]["statements"][0]["value"].clone();
        let mut ast = json!({"encoding_version":1, "body":{
            "parameters":["Sequence<U8>", "Vector<U8>"], "result":"u8",
            "statements":[
                {"kind":"let", "id":2, "ty":"Vector<U8>", "initializer":clone},
                {"kind":"return","value":{"kind":"index","base":{"kind":"binding","id":2},
                    "index":{"kind":"integer","ty":"usize","value":"0"}}},
            ]
        }});
        body_hash(&ast).unwrap();
        let mut wrong = ast.clone();
        wrong["body"]["statements"][1]["value"]["base"]["id"] = json!(1);
        assert!(body_hash(&wrong).unwrap_err().to_string().contains("indexed read"));
        ast["body"]["statements"].as_array_mut().unwrap().insert(
            1,
            json!({
                "kind":"assign","place":{"kind":"local","id":2}, "value":{"kind":"binding","id":1}
            }),
        );
        assert!(body_hash(&ast).unwrap_err().to_string().contains("replace a byte vector"));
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
