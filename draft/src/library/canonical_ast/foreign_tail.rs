//! A synchronous unsafe package call with by-value parameters and an
//! unchanged return. No pointer dereference, invocation or capture occurs
//! in this fragment. The callee type is resolved from the retained pin.
use super::{PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, CallableKind, FunctionSignature, Result, CALLABLE_EFFECTS_LANGUAGE_VERSION as VERSION};
use serde_json::{json, Value};

pub const KIND: &str = "unsafe_package_tail";

#[derive(Debug, PartialEq)]
pub struct Tail {
    pub reference: PackageCall,
    pub parameters: Vec<Value>,
    pub arguments: Vec<usize>,
    pub result: Value,
}

fn aggregate_or_pointer(ty: &Value) -> bool {
    ty.as_str().is_some_and(|s| crate::is_c_indirect_type(VERSION, s))
        || ty.as_object().is_some_and(|fields| fields.len() == 1
            && ty["struct_impl_hash"].as_str().is_some_and(|hash| crate::check_hash(hash).is_ok()))
}

pub fn candidate(signature: &FunctionSignature) -> bool {
    let typed = &signature.typed;
    typed["safety"] == "unsafe" && typed["parameters"].as_array().into_iter().flatten()
        .map(|parameter| &parameter["type"]).chain([&typed["result"]]).any(aggregate_or_pointer)
}

impl Tail {
    pub fn body(&self) -> Result<Value> {
        let call = &self.reference;
        call.validate()?;
        // Require a permutation so no parameter can be duplicated or dropped.
        let mut slots = self.arguments.clone();
        slots.sort_unstable();
        if call.required_interface_hash != crate::semantic_identity::interface_hash(
            &call.qualified_interface, &call.required_contract_hash, &call.function_signature_hash,
        )? || !call.qualified_interface.starts_with(&format!("{}.", call.package_slot))
            || slots.into_iter().ne(0..self.parameters.len())
            || !self.parameters.iter().chain([&self.result]).any(aggregate_or_pointer)
            || !self.parameters.iter().chain([&self.result]).all(|ty|
                aggregate_or_pointer(ty) || ty.as_str().and_then(crate::c_scalar_type).is_some())
        {
            return Err(invalid("invalid typed foreign tail or retained interface"));
        }
        let arguments = self.arguments.iter().map(|index| json!({"kind":"binding","id":index})).collect::<Vec<_>>();
        Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
            "kind":KIND, "parameter_types":self.parameters, "return_type":self.result,
            "call":{"kind":"package_call","reference":call,"arguments":arguments}
        }}))
    }

    pub fn decode(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let tail = Self {
            reference: serde_json::from_value(body["call"]["reference"].clone())?,
            parameters: serde_json::from_value(body["parameter_types"].clone())?,
            result: body["return_type"].clone(),
            arguments: body["call"]["arguments"].as_array()
                .ok_or_else(|| invalid("missing foreign arguments"))?.iter()
                .map(|arg| serde_json::from_value(arg["id"].clone())).collect::<serde_json::Result<_>>()?,
        };
        if tail.body()? != *ast {
            return Err(invalid("noncanonical typed foreign call"));
        }
        Ok(tail)
    }

    pub fn check_types(&self, caller: &FunctionSignature, callee: &FunctionSignature) -> Result<()> {
        let parameters = |sig: &FunctionSignature| sig.typed["parameters"].as_array().into_iter()
            .flatten().map(|param| param["type"].clone()).collect::<Vec<_>>();
        if !candidate(caller) || !candidate(callee) || [caller, callee].iter().any(|s|
            s.callable_kind() != CallableKind::Synchronous || s.typed.get("type_parameters").is_some())
            || self.parameters != parameters(caller)
            || self.result != caller.typed["result"] || self.result != callee.typed["result"]
            || !self.arguments.iter().map(|&i| self.parameters.get(i)).eq(parameters(callee).iter().map(Some))
        {
            return Err(invalid("typed foreign arguments or result differ from the exact prototype"));
        }
        Ok(())
    }
}

pub(crate) fn check_admission(manifest: &crate::Manifest, function: &crate::semantic_identity::SemanticFunction) -> Result<()> {
    if function.canonical_body["body"]["kind"] == KIND {
        let tail = Tail::decode(&function.canonical_body)?;
        if manifest.language_version != VERSION || (function.arch.as_str(), function.os.as_str()) != ("x86_64","linux")
            || function.provided_contract_hash != super::bootstrap_stdio_forward::EMPTY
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
    let import = crate::unified_imports::resolve_import(&imports, &call.package_slot, crate::unified_imports::ImportType::NativePackage)?;
    let mut edges = package.tables["verification_obligations"].values().filter(|edge|
        edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == key);
    if import.version.is_none() || interface["function_signature_hash"] != call.function_signature_hash
        || interface["public_contract_hash"] != call.required_contract_hash
        || interface["name"] != call.qualified_interface
        || !edges.next().is_some_and(|edge| edge["caller_required_contract_hash"] == call.required_contract_hash)
        || edges.next().is_some()
    {
        return Err(invalid("foreign tail requires the exact retained interface and one selected edge"));
    }
    tail.check_types(&package.function_signature(row)?, &package.function_signature(interface)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreign_tail_binds_each_argument_once_and_rejects_extra_metadata() {
        let signature = "1".repeat(64);
        let contract = super::super::bootstrap_stdio_forward::EMPTY;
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
            arguments: vec![1, 0],
            result: json!("CMutPtr<I32>"),
        };
        let mut ast = tail.body().unwrap();
        assert_eq!(Tail::decode(&ast).unwrap(), tail);
        ast["body"]["call"]["arguments"][0]["cast"] = json!("I32");
        assert!(Tail::decode(&ast).is_err());
        for slots in [vec![0, 0], vec![1], vec![2, 0]] {
            tail.arguments = slots;
            assert!(tail.body().is_err());
        }
        tail.arguments = vec![0, 1];
        tail.reference.function_signature_hash = "2".repeat(64);
        assert!(tail.body().is_err());
    }
}
