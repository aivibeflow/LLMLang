//! Typed package instantiation. The reference pins the generic declaration. Only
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
    /// A retained interface uses floating body types, including Boolean
    /// and integer arguments or results of a floating operation.
    Floating { floating: super::FloatCallSignature },
    /// One exact, synchronous terminal call with shared sequence parameters.
    SharedSequence { shared_sequence: super::RecordCallSignature },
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
    /// Shared generic parameters borrow their complete inputs. Keep the
    /// declaration and substitutions, never an inferred provider identity.
    GenericShared {
        shared_declaration: String,
        type_arguments: Vec<BodyType>,
    },
    Specialized {
        /// Older rows omit the text when their hash resolves to a known prototype.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        declaration: Option<String>,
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

/// The operation is determined by the generic bound and the ordered operand types.
/// Provider identity and the contract are checked independently of this inference.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ByteVectorOperation { Clone, Extend, Push }

/// Preserve every namespace component and reject paths with type arguments.
pub(crate) fn qualified_path(path: &syn::ExprPath) -> Option<String> {
    if !path.attrs.is_empty() || path.qself.is_some() {
        return None;
    }
    qualified_name(&path.path)
}

pub(crate) fn qualified_name(path: &syn::Path) -> Option<String> {
    (path.leading_colon.is_none() && path.segments.len() >= 2
        && path.segments.iter().all(|s| s.arguments.is_none()))
        .then(|| path.segments.iter().map(|s| s.ident.to_string()).collect::<Vec<_>>().join("."))
}

fn checked_interface(reference: &PackageCall) -> Result<()> {
    reference.validate()?;
    if reference.required_interface_hash != crate::semantic_identity::interface_hash(
        &reference.qualified_interface, &reference.required_contract_hash, &reference.function_signature_hash,
    )? {
        return Err(invalid("inconsistent byte package requirement"));
    }
    Ok(())
}

fn vector_signature(reference: &PackageCall, text: &str) -> Result<crate::FunctionSignature> {
    checked_interface(reference)?;
    crate::resolve_function_signature(
        &super::file_acquisition::manifest(), &reference.function_signature_hash, text,
    )
}

impl ByteVectorOperation {
    pub fn from_typed(typed: &Value) -> Option<Self> {
        use crate::named_function_text::{vector_clone_parameter, vector_extend_parameters, vector_push_parameters};
        if vector_clone_parameter(typed).is_some() {
            Some(Self::Clone)
        } else if vector_extend_parameters(typed).is_some() {
            Some(Self::Extend)
        } else {
            vector_push_parameters(typed).map(|_| Self::Push)
        }
    }

    // Old, independently replayable rows retain only a signature hash.
    // Recover its exact preimage; no package or interface name selects a role.
    pub(super) fn legacy_text(hash: &str) -> Option<&'static str> {
        static TEXTS: std::sync::OnceLock<[(String, &str); 3]> = std::sync::OnceLock::new();
        TEXTS.get_or_init(|| {
            let manifest = super::file_acquisition::manifest();
            [
                "<T>(value: CloneSequence<T>) -> Vector<T>",
                "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit",
                "<T>(output: MutVector<T>, value: T) -> Unit",
            ].map(|text| (crate::signature::digest(&manifest, text), text))
        }).iter().find_map(|(pin, text)| (pin == hash).then_some(*text))
    }

    pub fn resolve(reference: &PackageCall) -> Result<Self> {
        let text = Self::legacy_text(&reference.function_signature_hash)
            .ok_or_else(|| invalid("missing generic vector declaration"))?;
        Self::resolve_text(reference, text)
    }

    fn from_signature(signature: &crate::FunctionSignature) -> Result<Self> {
        Self::from_typed(&signature.typed).ok_or_else(|| invalid("unsupported generic byte vector prototype"))
    }

    fn resolve_text(reference: &PackageCall, text: &str) -> Result<Self> {
        Self::from_signature(&vector_signature(reference, text)?)
    }

    pub(crate) fn pair(clone: &PackageCall, append: &PackageCall) -> bool {
        Self::resolve(clone).ok() == Some(Self::Clone) && Self::resolve(append).ok() == Some(Self::Extend)
    }

    fn instance(self, declaration: Option<String>) -> PackageCallSignature {
        let byte = Box::new(BodyType::Scalar(ScalarType::U8));
        let sequence = BodyType::Sequence { role: BorrowRole::Shared, element: byte.clone() };
        let vector = |borrow| BodyType::Owner { element: byte.clone(), kind: OwnerKind::Vector, borrow };
        let (parameters, argument_roles, result) = match self {
            Self::Clone => (vec![sequence], vec![ArgumentRole::Shared], vector(OwnerBorrow::Owned)),
            Self::Extend => (
                vec![vector(OwnerBorrow::Exclusive), sequence],
                vec![ArgumentRole::Exclusive, ArgumentRole::Shared], BodyType::Unit,
            ),
            Self::Push => (
                vec![vector(OwnerBorrow::Exclusive), BodyType::Scalar(ScalarType::U8)],
                vec![ArgumentRole::Exclusive, ArgumentRole::Value], BodyType::Unit,
            ),
        };
        PackageCallSignature::Specialized {
            declaration, type_arguments: [ScalarType::U8], parameters, argument_roles, result,
        }
    }
}

impl PackageCallSignature {
    pub(super) fn bounded_append_hash() -> &'static str {
        static HASH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        HASH.get_or_init(|| crate::signature::digest(
            &super::file_acquisition::manifest(),
            r#"(output: "&mut Allocation<U8>", input: Sequence<U8>) -> Bool"#,
        ))
    }

    pub fn bounded_byte_append(reference: &PackageCall) -> Result<Self> {
        checked_interface(reference)?;
        if reference.function_signature_hash != Self::bounded_append_hash() {
            return Err(invalid("expected a bounded byte append declaration"));
        }
        Ok(Self::BoundedAppend { bounded_append: BoundedAppend::Bytes })
    }

    /// Detached historical records retain a signature hash without declaration text.
    pub fn byte_vector(reference: &PackageCall) -> Result<Self> {
        let text = ByteVectorOperation::legacy_text(&reference.function_signature_hash)
            .ok_or_else(|| invalid("missing generic vector declaration"))?;
        Self::specialize_byte_vector(&vector_signature(reference, text)?)
    }

    /// Instantiate a resolved generic prototype at U8. This derives the
    /// value and borrowing roles only. Interface selection, contract and
    /// implementation proofs belong to the selected package graph.
    pub fn specialize_byte_vector(signature: &crate::FunctionSignature) -> Result<Self> {
        Ok(ByteVectorOperation::from_signature(signature)?.instance(None))
    }

    /// Preserve the complete declaration for standalone replay of other generic spellings.
    pub fn byte_vector_with_declaration(reference: &PackageCall, text: &str) -> Result<Self> {
        let op = ByteVectorOperation::resolve_text(reference, text)?;
        let declaration = ByteVectorOperation::legacy_text(&reference.function_signature_hash)
            .is_none().then(|| text.to_owned());
        Ok(op.instance(declaration))
    }

    pub fn vector_operation(&self, reference: &PackageCall) -> Result<ByteVectorOperation> {
        let Self::Specialized { declaration, .. } = self else {
            return Err(invalid("expected a package call specialization"));
        };
        let operation = match declaration {
            Some(text) if ByteVectorOperation::legacy_text(&reference.function_signature_hash).is_none() =>
                ByteVectorOperation::resolve_text(reference, text)?,
            Some(_) => return Err(invalid("redundant vector declaration")),
            None => ByteVectorOperation::resolve(reference)?,
        };
        if operation.instance(declaration.clone()) != *self {
            return Err(invalid("inconsistent byte vector specialization"));
        }
        Ok(operation)
    }

    /// Infer every type variable from shared sequence operands. The result
    /// must be a scalar independent of the payload, so no loan escapes.
    pub fn shared_instance(
        reference: &PackageCall,
        declaration: &str,
        actual: &[BodyType],
    ) -> Result<(Self, BodyType)> {
        let bad = || invalid("inconsistent shared generic call");
        checked_interface(reference)?;
        let signature = crate::resolve_function_signature(
            &super::file_acquisition::manifest(), &reference.function_signature_hash, declaration,
        )?;
        let typed = &signature.typed;
        let variables: Vec<String> = serde_json::from_value(typed["type_parameters"].clone())
            .map_err(|_| bad())?;
        let parameters = typed["parameters"].as_array().ok_or_else(bad)?;
        if variables.is_empty() || variables.len() > super::CANONICAL_TYPE_VARIABLES.len()
            || parameters.len() != actual.len() || typed.get("callable_kind").is_some()
            || typed.get("safety").is_some()
        {
            return Err(bad());
        }
        let mut inferred = vec![None; variables.len()];
        for (parameter, argument) in parameters.iter().zip(actual) {
            let formal = parameter["type"].as_str().ok_or_else(bad)?;
            let BodyType::Sequence { role: BorrowRole::Shared, element: parameter_element } =
                super::parse_unified_body_type_annotation_in(formal, &variables)? else {
                return Err(bad());
            };
            let BodyType::TypeVar { name } = parameter_element.as_ref() else {
                return Err(bad());
            };
            let index = super::CANONICAL_TYPE_VARIABLES[..variables.len()].iter()
                .position(|v| *v == name).ok_or_else(bad)?;
            let BodyType::Sequence { role: BorrowRole::Shared, element } = argument else {
                return Err(bad());
            };
            super::check_sequence_element(element)?;
            super::check_type_variable_tree(element)?;
            if inferred[index].replace(element.as_ref()).is_some_and(|prior| prior != element.as_ref()) {
                return Err(bad());
            }
        }
        let type_arguments = inferred.into_iter()
            .map(|ty| ty.cloned().ok_or_else(bad)).collect::<Result<_>>()?;
        let result = super::parse_unified_body_type_annotation_in(
            typed["result"].as_str().ok_or_else(bad)?, &[],
        )?;
        if !matches!(result, BodyType::Scalar(_)) {
            return Err(bad());
        }
        Ok((Self::GenericShared { shared_declaration: declaration.to_owned(), type_arguments }, result))
    }

    pub(super) fn check_instance(&self, reference: &PackageCall, actual: &[BodyType]) -> Result<BodyType> {
        if let Self::GenericShared { shared_declaration, .. } = self {
            let (expected, result) = Self::shared_instance(reference, shared_declaration, actual)?;
            if expected != *self {
                return Err(invalid("shared generic substitution differs from the operands"));
            }
            return Ok(result);
        }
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
        self.vector_operation(reference)?;
        if actual.len() != parameters.len() {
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

    fn requirement(declaration: &str) -> PackageCall {
        let hash = crate::signature::digest(&super::super::file_acquisition::manifest(), declaration);
        let contract = "ab".repeat(32);
        let name = "inventory.measure";
        PackageCall {
            package_slot: "inventory".into(),
            qualified_interface: name.into(),
            required_interface_hash: interface_hash(name, &contract, &hash).unwrap(),
            required_contract_hash: contract,
            function_signature_hash: hash,
        }
    }

    #[test]
    fn shared_call_rechecks_declaration_reference_and_actual_substitution() {
        let declaration = "<Item>(items: Sequence<Item>) -> USize";
        let mut ast = clone_body();
        ast["body"]["parameters"] = json!(["Sequence<U16>"]);
        ast["body"]["result"] = json!("usize");
        let call = &mut ast["body"]["statements"][0]["value"];
        call["reference"] = json!(requirement(declaration));
        call["signature"] = json!({"shared_declaration":declaration,"type_arguments":["u16"]});
        body_hash(&ast).unwrap();
        assert!(contains_specialization(&ast));
        for (path, value) in [
            ("signature/shared_declaration", json!("<Item>(items: Sequence<Item>) -> Bool")),
            ("signature/type_arguments", json!(["u8"])),
            ("reference/qualified_interface", json!("inventory.other")),
            ("reference/required_contract_hash", json!("cd".repeat(32))),
            ("arguments/0/id", json!(1)),
            ("arguments", json!([])),
        ] {
            let mut changed = ast.clone();
            *changed.pointer_mut(&format!("/body/statements/0/value/{path}")).unwrap() = value;
            assert!(body_hash(&changed).is_err(), "{path}");
        }
        ast["body"]["parameters"] = json!(["MutSequence<U16>"]);
        assert!(body_hash(&ast).is_err());
    }

    #[test]
    fn shared_inference_unifies_repeated_variables_in_declaration_order() {
        let text = "<A, B>(lhs: Sequence<B>, rhs: Sequence<A>, other: Sequence<B>) -> Bool";
        let infer = |text: &str, operands: &[&str]| {
            let args = operands.iter().map(|name|
                super::super::parse_unified_body_type_annotation_in(name, &["Element".into()]).unwrap()
            ).collect::<Vec<_>>();
            PackageCallSignature::shared_instance(&requirement(text), text, &args)
        };
        let a = "Sequence<Element>";
        let b = "Sequence<U32>";
        let (signature, result) = infer(text, &[b, a, b]).unwrap();
        assert_eq!(result, BodyType::Scalar(ScalarType::Bool));
        assert_eq!(json!(signature)["type_arguments"], json!([BodyType::TypeVar { name: "T".into() }, "u32"]));
        assert!(infer(text, &[b, a, a]).is_err());
        assert!(infer("<A, B>(input: Sequence<A>) -> Bool", &[b]).is_err());
        assert!(infer("<A>(input: Sequence<A>) -> A", &[b]).is_err());
    }

    fn clone_body() -> Value {
        let pin = "e4cba34dc9aac60b92da6b8798ad5d8a28b66dd19335857acf4d2ed1a7d1147f";
        let contract = "77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f";
        json!({"encoding_version":1,"body":{
            "parameters":["Sequence<U8>"], "result":"Vector<U8>",
            "statements":[{"kind":"return","value":{
                "kind":"package_call",
                "reference":{
                    "package_slot":"containers", "qualified_interface":"containers.copy",
                    "required_interface_hash":interface_hash("containers.copy",contract,pin).unwrap(),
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
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        // Parameter names participate in the retained signature, but
        // selecting the argument adaptations depends on their types.
        let specialize = |text| {
            PackageCallSignature::specialize_byte_vector(
                &crate::parse_function_signature(&manifest, text).unwrap(),
            )
        };
        assert_eq!(
            json!(specialize("<E>(items: CloneSequence<E>) -> Vector<E>").unwrap()),
            ast["body"]["statements"][0]["value"]["signature"],
        );
        assert!(specialize("<E>(items: CloneSequence<E>) -> E").is_err());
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
        reference["required_interface_hash"] = json!(interface_hash("containers.copy", contract, &fake).unwrap());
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
            package_slot: "containers".into(),
            qualified_interface: "containers.append".into(),
            required_interface_hash: interface_hash("containers.append", contract, pin).unwrap(),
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
