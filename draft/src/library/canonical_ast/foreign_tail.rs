//! A synchronous unsafe package call with by-value operands and an
//! unchanged return. Explicit record reads copy the value. Raw pointer
//! dereferences, borrowed results and captures are excluded.
//! The callee type is resolved from the retained pin.
use super::{DirectCall, PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, CallableKind, FunctionSignature, Result, CALLABLE_EFFECTS_LANGUAGE_VERSION as VERSION};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const KIND: &str = "unsafe_package_tail";

/// A choice reads a boolean and exactly one parameter. Both alternatives
/// must have the same copyable representation. Never synthesize a reference.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Argument<T> {
    Binding { id: T },
    BorrowCopy { id: T },
    Choice { condition: T, when_true: T, when_false: T },
}

impl Argument<usize> {
    fn kind<'a>(&self, parameters: &'a [Value]) -> Result<&'a Value> {
        let get = |id: usize| parameters.get(id).ok_or_else(|| invalid("missing foreign parameter"));
        match *self {
            Self::Binding { id } if !borrowed(get(id)?) => get(id),
            Self::BorrowCopy { id } if borrowed(get(id)?) => Ok(&get(id)?["type"]),
            Self::Binding { .. } | Self::BorrowCopy { .. } =>
                Err(invalid("only an explicit borrowed record read may supply a foreign copy")),
            Self::Choice { condition, when_true, when_false } => {
                let kind = get(when_true)?;
                if get(condition)? != "Bool" || get(when_false)? != kind
                    || !(kind.get("struct_impl_hash").is_some()
                        || kind.as_str().and_then(|s| crate::c_pointer_type(VERSION, s)).is_some())
                {
                    return Err(invalid("foreign choice requires Bool and identical record or data-pointer types"));
                }
                Ok(kind)
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Tail {
    pub reference: PackageCall,
    pub parameters: Vec<Value>,
    pub arguments: Vec<Argument<usize>>,
    pub result: Value,
    /// Ordered by ABI parameter position. Each noncapturing thunk
    /// calls one exact checked application.
    pub callbacks: BTreeMap<usize, DirectCall>,
}

fn borrowed(ty: &Value) -> bool {
    crate::structure::receiver_type(ty).is_some_and(|(pin, mode)|
        mode != crate::structure::ReceiverMode::Owned && crate::check_hash(pin).is_ok())
}

fn aggregate_or_pointer(ty: &Value) -> bool {
    ty.as_str().is_some_and(|s| crate::is_c_indirect_type(VERSION, s))
        || ty.as_object().is_some_and(|fields| fields.len() == 1
            && ty["struct_impl_hash"].as_str().is_some_and(|hash| crate::check_hash(hash).is_ok()))
}

pub fn candidate(signature: &FunctionSignature) -> bool {
    let typed = &signature.typed;
    typed["safety"] == "unsafe" && typed["parameters"].as_array().into_iter().flatten()
        .map(|parameter| &parameter["type"]).chain([&typed["result"]]).any(|ty| aggregate_or_pointer(ty) || borrowed(ty))
}

impl Tail {
    pub fn body(&self) -> Result<Value> {
        let call = &self.reference;
        call.validate()?;
        // Require a permutation so no parameter can be duplicated or dropped.
        let mut slots = Vec::new();
        for arg in &self.arguments {
            arg.kind(&self.parameters)?;
            match *arg {
                Argument::Binding { id } | Argument::BorrowCopy { id } => slots.push(id),
                Argument::Choice { condition, when_true, when_false } =>
                    slots.extend([condition, when_true, when_false]),
            }
        }
        slots.sort_unstable();
        if call.required_interface_hash != crate::semantic_identity::interface_hash(
            &call.qualified_interface, &call.required_contract_hash, &call.function_signature_hash,
        )? || !crate::unified_imports::slot_prefixes_interface(&call.package_slot, &call.qualified_interface)?
            || slots.into_iter().ne(0..self.parameters.len())
            || (self.callbacks.is_empty() && !self.parameters.iter().chain([&self.result]).any(|ty| aggregate_or_pointer(ty) || borrowed(ty)))
            || borrowed(&self.result)
            || !self.parameters.iter().chain([&self.result]).all(|ty|
                aggregate_or_pointer(ty) || borrowed(ty) || ty.as_str().and_then(crate::c_scalar_type).is_some())
        {
            return Err(invalid("invalid typed foreign tail or retained interface"));
        }
        let mut arguments = self.arguments.iter().map(|arg| json!(arg)).collect::<Vec<_>>();
        for (index, reference) in &self.callbacks {
            reference.validate()?;
            if *index > arguments.len() || reference.required_contract_hash != call.required_contract_hash {
                return Err(invalid("invalid checked C callback position or contract"));
            }
            arguments.insert(*index, json!({"kind":"c_function","convention":"C",
                "body":{"kind":"direct_call","reference":reference,"arguments":[{"kind":"binding","id":0}]}}));
        }
        Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
            "kind":KIND, "parameter_types":self.parameters, "return_type":self.result,
            "call":{"kind":"package_call","reference":call,"arguments":arguments}
        }}))
    }

    pub fn decode(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let mut arguments = Vec::new();
        let mut callbacks = BTreeMap::new();
        for (index, arg) in body["call"]["arguments"].as_array()
            .ok_or_else(|| invalid("missing foreign arguments"))?.iter().enumerate()
        {
            if arg["kind"] == "c_function" {
                callbacks.insert(index, serde_json::from_value(arg["body"]["reference"].clone())?);
            } else {
                arguments.push(serde_json::from_value(arg.clone())?);
            }
        }
        let tail = Self {
            reference: serde_json::from_value(body["call"]["reference"].clone())?,
            parameters: serde_json::from_value(body["parameter_types"].clone())?,
            result: body["return_type"].clone(),
            arguments,
            callbacks,
        };
        if tail.body()? != *ast {
            return Err(invalid("noncanonical typed foreign call"));
        }
        Ok(tail)
    }

    pub fn check_types(&self, caller: &FunctionSignature, callee: &FunctionSignature) -> Result<()> {
        let parameters = |sig: &FunctionSignature| sig.typed["parameters"].as_array().into_iter()
            .flatten().map(|param| param["type"].clone()).collect::<Vec<_>>();
        let mut expected = parameters(callee);
        for index in self.callbacks.keys().rev() {
            if expected.get(*index).and_then(Value::as_str)
                .and_then(|s| crate::c_function_type(VERSION, s)).is_none()
            {
                return Err(invalid("C callback requires a function pointer operand"));
            }
            expected.remove(*index);
        }
        if caller.typed["safety"] != "unsafe" || !candidate(callee) || [caller, callee].iter().any(|s|
            s.callable_kind() != CallableKind::Synchronous || s.typed.get("type_parameters").is_some())
            || self.parameters != parameters(caller)
            || self.result != caller.typed["result"] || self.result != callee.typed["result"]
            || !self.arguments.iter().map(|arg| arg.kind(&self.parameters)).collect::<Result<Vec<_>>>()?
                .into_iter().eq(expected.iter())
        {
            return Err(invalid("typed foreign arguments or result differ from the exact prototype"));
        }
        Ok(())
    }

    pub fn check_callback(&self, package: &crate::Package, required: &FunctionSignature) -> Result<()> {
        for (index, reference) in &self.callbacks {
            self.check_slot(package, required, *index, reference)?;
        }
        Ok(())
    }

    fn check_slot(&self, package: &crate::Package, required: &FunctionSignature,
        index: usize, reference: &DirectCall) -> Result<()> {
        let row = package.tables["functions"].get(&reference.impl_hash)
            .ok_or_else(|| invalid("missing checked C callback application"))?;
        let signature = package.function_signature(row)?.typed;
        let spelling = required.typed["parameters"][index]["type"].as_str().unwrap_or_default();
        let (inputs, result) = crate::c_function_type(VERSION, spelling)
            .ok_or_else(|| invalid("invalid C callback operand"))?;
        let operand = |name: &str| crate::c_callback_record(name)
            .map_or_else(|| json!(name), |(record, _)| json!({"struct_impl_hash":record}));
        if crate::checked_callback::record_operand(&signature).is_some() && inputs.as_slice() != [result] {
            return Err(invalid("aggregate callback requires the same input and result layout"));
        }
        if crate::checked_callback::Application::from_body(&row["canonical_body"])?.is_none()
            || crate::target_scope(row)? != ("", "")
            || row["provided_contract_hash"] != reference.required_contract_hash
            || (!crate::checked_callback::identity_shape(&signature) && signature.as_object().map(|s| s.len()) != Some(2))
            || signature["parameters"].as_array().map(Vec::len) != Some(1)
            || inputs.len() != 1 || signature["parameters"][0]["type"] != operand(inputs[0])
            || signature["result"] != operand(result)
        {
            return Err(invalid("C callback requires an exact portable checked application and ABI"));
        }
        Ok(())
    }
}

pub(crate) fn check_admission(manifest: &crate::Manifest, function: &crate::semantic_identity::SemanticFunction) -> Result<()> {
    if function.canonical_body["body"]["kind"] == KIND {
        let tail = Tail::decode(&function.canonical_body)?;
        if manifest.language_version != VERSION || (function.arch.as_str(), function.os.as_str()) != ("x86_64","linux")
            || function.provided_contract_hash != crate::named_function_text::empty_function_contract()
            || tail.reference.required_contract_hash != function.provided_contract_hash
            || function.named_text.is_none()
        {
            return Err(invalid("unsafe foreign tail requires exact named Linux scope and rule-free contracts"));
        }
    }
    Ok(())
}

pub(crate) fn check_archive(package: &crate::Package, key: &str, row: &Value) -> Result<()> {
    let tail = Tail::decode(&row["canonical_body"])?;
    let call = &tail.reference;
    let interface = package.tables["interfaces"].get(&call.required_interface_hash)
        .ok_or_else(|| invalid("missing retained foreign interface"))?;
    let imports = crate::unified_imports::from_rows(&package.tables["imports"], true)?;
    let candidates = crate::unified_imports::retained_qualified_candidates(
        &imports, &package.tables["interfaces"], &call.qualified_interface,
    )?.ok_or_else(|| invalid("missing foreign package import"))?;
    let (slot, name) = crate::unified_imports::resolve_qualified_interface(
        &call.qualified_interface, &imports, &candidates,
    )?;
    if slot != call.package_slot || name != call.qualified_interface {
        return Err(invalid("foreign tail differs from the caller's declared import"));
    }
    let import = crate::unified_imports::resolve_import(&imports, slot, crate::unified_imports::ImportType::NativePackage)?;
    let edges = package.tables["verification_obligations"].values().filter(|edge|
        edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == key).collect::<Vec<_>>();
    // Compatibility rows describe edges, while the AST retains every slot.
    let applications: BTreeSet<_> = tail.callbacks.values().map(|cb| &cb.impl_hash).collect();
    if import.version.is_none() || interface["function_signature_hash"] != call.function_signature_hash
        || interface["public_contract_hash"] != call.required_contract_hash
        || interface["name"] != call.qualified_interface
        || edges.len() != 1 + applications.len()
        || edges.iter().any(|edge| edge["caller_required_contract_hash"] != call.required_contract_hash)
        || applications.iter().any(|id| !edges.iter().any(|edge| edge["callee_impl_hash"] == id.as_str()))
    {
        return Err(invalid("foreign tail requires the exact retained interface and exact selected edges"));
    }
    let required = package.function_signature(interface)?;
    tail.check_types(&package.function_signature(row)?, &required)?;
    tail.check_callback(package, &required)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreign_tail_binds_each_argument_once_and_rejects_extra_metadata() {
        let signature = "1".repeat(64);
        let contract = crate::named_function_text::empty_function_contract();
        let name = "vendor.adapt";
        let mut tail = Tail {
            reference: PackageCall {
                package_slot: "vendor".into(),
                qualified_interface: name.into(),
                required_interface_hash: crate::semantic_identity::interface_hash(name, contract, &signature).unwrap(),
                required_contract_hash: contract.into(),
                function_signature_hash: signature,
            },
            parameters: vec![json!("CMutPtr<I32>"), json!("CMutPtr<I32>")],
            arguments: vec![Argument::Binding { id: 1 }, Argument::Binding { id: 0 }],
            callbacks: BTreeMap::new(),
            result: json!("CMutPtr<I32>"),
        };
        let mut ast = tail.body().unwrap();
        assert_eq!(Tail::decode(&ast).unwrap(), tail);
        ast["body"]["call"]["arguments"][0]["cast"] = json!("I32");
        assert!(Tail::decode(&ast).is_err());
        for slots in [vec![0, 0], vec![1], vec![2, 0]] {
            tail.arguments = slots.into_iter().map(|id| Argument::Binding { id }).collect();
            assert!(tail.body().is_err());
        }
        tail.arguments = vec![Argument::Binding { id: 0 }, Argument::Binding { id: 1 }];
        let reference = DirectCall {
            impl_hash: "3".repeat(64),
            required_contract_hash: contract.into(),
        };
        tail.callbacks.insert(0, reference.clone());
        tail.callbacks.insert(2, reference);
        let mut ast = tail.body().unwrap();
        assert_eq!(Tail::decode(&ast).unwrap(), tail);
        ast["body"]["call"]["arguments"][2]["convention"] = json!("stdcall");
        assert!(Tail::decode(&ast).is_err());
        tail.parameters.push(json!("Bool"));
        tail.arguments = vec![Argument::Choice { condition: 2, when_true: 0, when_false: 1 }];
        assert!(tail.body().is_ok());
        tail.parameters[1] = json!("CConstPtr<I32>");
        assert!(tail.body().is_err());
        tail.parameters[1] = json!("CMutPtr<I32>");
        let record = json!({"struct_impl_hash": "4".repeat(64)});
        tail.parameters = vec![json!({"borrow":"exclusive", "type":record})];
        tail.arguments = vec![Argument::BorrowCopy { id: 0 }];
        assert_eq!(Tail::decode(&tail.body().unwrap()).unwrap(), tail);
        let raw_result = tail.result.clone();
        tail.result = tail.parameters[0].clone();
        assert!(tail.body().is_err());
        tail.result = raw_result;
        for invalid in [
            json!("CMutPtr<I32>"), record.clone(), json!({"borrow":"shared","type":"CMutPtr<I32>"}),
            json!({"borrow":"owned","type":record}), json!({"borrow":"shared","type":record,"retain":true}),
        ] {
            tail.parameters[0] = invalid;
            assert!(tail.body().is_err());
        }
        tail.parameters[0] = json!({"borrow":"shared", "type":record});
        assert!(tail.body().is_ok());
        tail.reference.function_signature_hash = "2".repeat(64);
        assert!(tail.body().is_err());
    }
}
