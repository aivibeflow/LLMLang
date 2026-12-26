//! Comparison typing for ordinary tail calls with dependent byte borrows.

use super::{
    AbiOperand, BodyType, BorrowRole, Expression, PackageCall, PackageCallSignature, ScalarBody, ScalarCallableForm,
    ScalarCallableKind, ScalarType, Statement,
};
use crate::{check_forwarded_byte_buffers, invalid, ByteBufferAccess, DependentByteBuffer, FunctionSignature, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub mod extent;
pub mod reachability;

/// Exact subject of a comparison query. The ordinal follows the decoded
/// body's call-site order. The contract hash identifies the subject.
#[derive(Clone, Copy, Serialize)]
pub struct SiteScope<'a> {
    pub caller_package: &'a str,
    pub body_hash: &'a str,
    pub function_signature_hash: &'a str,
    pub provided_contract_hash: &'a str,
    pub arch: &'a str,
    pub os: &'a str,
    pub call_site: usize,
}

impl SiteScope<'_> {
    /// Check the structural scope shared by the dependent-call queries.
    pub fn validate(self) -> Result<()> {
        for digest in [self.body_hash, self.function_signature_hash, self.provided_contract_hash] {
            crate::check_hash(digest)?;
        }
        if self.caller_package.is_empty() || !crate::valid_binding_target(self.arch, self.os) {
            return Err(invalid("invalid dependent call scope"));
        }
        Ok(())
    }
}

/// A Boolean input expression in the dependent-call verification fragment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BooleanOperand {
    Literal(bool),
    Parameter(usize),
}

/// A predicate on entry parameters required to reach a call site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BranchCondition {
    pub condition: BooleanOperand,
    pub expected: bool,
}

/// The memory precondition carried by a dependent byte loan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtentAccess {
    InitializedReadableRange,
    ExclusiveWritableRange,
}

/// Callee and caller parameter positions for one required byte range.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ExtentObligation {
    pub callee_parameter: usize,
    pub callee_extent_parameter: usize,
    pub buffer_parameter: usize,
    pub extent_parameter: usize,
    pub requires: ExtentAccess,
}

/// A returning call and its obligations derived from the canonical body.
#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CallSite {
    pub path_conditions: Vec<BranchCondition>,
    pub requirement: PackageCall,
    pub argument_parameters: Vec<usize>,
    pub extent_obligations: Vec<ExtentObligation>,
}

/// Call-entry evidence for this branch and its unchanged input loans.
/// The typed entry capabilities and separation remain premises.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SiteEvidence {
    pub path: reachability::Evidence,
    pub extents: Vec<extent::Evidence>,
    pub separation: extent::SeparationEvidence,
}

impl SiteEvidence {
    /// Construct evidence from a typed occurrence and its caller entry loans.
    pub fn construct(scope: SiteScope<'_>, entry: &[extent::EntryLoan], site: &CallSite) -> Result<Self> {
        let path = reachability::construct(scope, &site.path_conditions)?;
        let extents = (0..site.extent_obligations.len()).map(|extent_index| {
            extent::construct(&extent::Query { scope, entry_loans: entry, site, extent_index })
        }).collect::<Result<Vec<_>>>()?;
        let separation = extent::construct_separation(scope, entry, site, &extents)?;
        Ok(Self { path, extents, separation })
    }

    /// Replay guard, extent and separation evidence against the supplied occurrence.
    pub fn check(&self, scope: SiteScope<'_>, entry: &[extent::EntryLoan], site: &CallSite) -> Result<()> {
        reachability::check(scope, &site.path_conditions, &self.path)?;
        extent::check_separation(scope, entry, site, &self.extents, &self.separation)
    }
}

/// Substitute checked caller operands into a resolved callee loan.
pub fn extent_obligation(loan: DependentByteBuffer, arguments: &[usize]) -> Result<ExtentObligation> {
    let slot = |id| arguments.get(id).copied().ok_or_else(|| invalid("missing dependent operand"));
    Ok(ExtentObligation {
        callee_parameter: loan.parameter,
        callee_extent_parameter: loan.length_parameter,
        buffer_parameter: slot(loan.parameter)?,
        extent_parameter: slot(loan.length_parameter)?,
        requires: match loan.access {
            ByteBufferAccess::Read => ExtentAccess::InitializedReadableRange,
            ByteBufferAccess::Write => ExtentAccess::ExclusiveWritableRange,
        },
    })
}

/// A prototype projected from a resolved signature for body comparison.
pub struct Prototype {
    pub parameters: Vec<BodyType>,
    pub result: ScalarType,
}

/// Project positional extents and scalar operands from the exact signature.
/// Other operand and result families require their own comparison support.
pub fn prototype(signature: &FunctionSignature) -> Result<Option<Prototype>> {
    if signature.dependent_byte_buffers()?.is_empty() {
        return Ok(None);
    }
    Ok(scoped_abi_prototype(signature)?
        .filter(|prototype| !prototype.parameters.iter().any(|ty| matches!(ty, BodyType::ScopedCString | BodyType::ScopedStatOutput))))
}

/// Project a returning ABI wrapper prototype, including scalar descriptor operations.
pub fn scoped_abi_prototype(signature: &FunctionSignature) -> Result<Option<Prototype>> {
    let borrows = signature.dependent_byte_buffers()?;
    let typed = &signature.typed;
    if typed.get("safety").is_some()
        || typed.get("callable_kind").is_some() || typed.get("type_parameters").is_some()
    {
        return Ok(None);
    }
    let Some(result) = scalar(&typed["result"]) else { return Ok(None) };
    let parameters = typed["parameters"].as_array().ok_or_else(|| invalid("missing dependent prototype parameters"))?;
    let mut projected = Vec::with_capacity(parameters.len());
    for (position, parameter) in parameters.iter().enumerate() {
        if let Some(borrow) = borrows.iter().find(|borrow| borrow.parameter == position) {
            let extent_parameter = u32::try_from(borrow.length_parameter)
                .map_err(|_| invalid("dependent extent position exceeds u32"))?;
            let role = match borrow.access {
                ByteBufferAccess::Read => BorrowRole::Shared,
                ByteBufferAccess::Write => BorrowRole::Exclusive,
            };
            projected.push(BodyType::DependentBytes { extent_parameter, role });
        } else if parameter["type"] == "MutPtr<stat>" {
            projected.push(BodyType::ScopedStatOutput);
        } else if parameter["type"] == "CString" {
            projected.push(BodyType::ScopedCString);
        } else if let Some(ty) = scalar(&parameter["type"]) {
            projected.push(BodyType::Scalar(ty));
        } else {
            return Ok(None);
        }
    }
    Ok(Some(Prototype { parameters: projected, result }))
}

/// Project a resolved scalar descriptor using the same USize body tag
/// as the active scalar lowering.
fn scalar(descriptor: &Value) -> Option<ScalarType> {
    let name = descriptor.as_str()?;
    if name == "USize" {
        return Some(ScalarType::Usize);
    }
    super::parse_body_type_annotation(name).ok()?.scalar()
}

/// Decode the canonical spelling used for a positional dependent parameter.
pub(super) fn parse_parameter(name: &str) -> Result<Option<BodyType>> {
    let (number, role) = if let Some(number) = name.strip_prefix("ReadBuffer<") {
        (number, BorrowRole::Shared)
    } else if let Some(number) = name.strip_prefix("WriteBuffer<") {
        (number, BorrowRole::Exclusive)
    } else {
        return Ok(None);
    };
    let extent_parameter = number.strip_suffix('>').and_then(|value| value.parse::<u32>().ok())
        .ok_or_else(|| invalid("dependent extent must be a parameter position"))?;
    let ty = BodyType::DependentBytes { extent_parameter, role };
    if ty.annotation_name() != name {
        return Err(invalid("noncanonical dependent extent position"));
    }
    Ok(Some(ty))
}

/// Recover the loans that are valid in a closed scalar and buffer prototype.
fn loans(parameters: &[BodyType]) -> Result<Vec<DependentByteBuffer>> {
    let mut loans = Vec::new();
    for (parameter, ty) in parameters.iter().enumerate() {
        match ty {
            BodyType::DependentBytes { extent_parameter, role } => {
                let length_parameter = *extent_parameter as usize;
                if parameters.get(length_parameter) != Some(&BodyType::Scalar(ScalarType::Usize)) {
                    return Err(invalid("dependent extent must name a Usize parameter"));
                }
                let access = match role {
                    BorrowRole::Shared => ByteBufferAccess::Read,
                    BorrowRole::Exclusive => ByteBufferAccess::Write,
                };
                loans.push(DependentByteBuffer { parameter, length_parameter, access });
            }
            BodyType::Scalar(_) => (),
            _ => return Err(invalid("unsupported dependent call parameter type")),
        }
    }
    if loans.is_empty() {
        return Err(invalid("dependent call requires a byte-buffer parameter"));
    }
    Ok(loans)
}

/// Check all returning paths in the ordinary synchronous comparison form.
pub(super) fn validate_body(body: &ScalarBody) -> Result<()> {
    if let [Statement::Return { value: Expression::PackageCall {
        reference, signature: PackageCallSignature::ScopedAbi { abi_operands, result }, arguments,
    } }] = body.statements.as_slice() {
        return validate_scoped_abi(body, reference, abi_operands, *result, arguments);
    }
    validate_with(body, &mut |_| Ok(()))
}

/// Validate the exact returning transfer or descriptor prototype and native words.
fn validate_scoped_abi(
    body: &ScalarBody, reference: &PackageCall, abi_operands: &[AbiOperand; 7],
    result: ScalarType, arguments: &[Expression],
) -> Result<()> {
    reference.validate()?;
    if body.callable_form != ScalarCallableForm::Ordinary || body.callable_kind != ScalarCallableKind::Synchronous
        || result != ScalarType::I64 || body.result != BodyType::Scalar(result)
        || reference.package_slot != "builtin" || reference.qualified_interface != "builtin.syscall"
        || reference.required_interface_hash != crate::semantic_identity::interface_hash(
            &reference.qualified_interface, &reference.required_contract_hash, &reference.function_signature_hash,
        )?
    {
        return Err(invalid("scoped ABI comparison requires the exact returning syscall prototype"));
    }
    let [Expression::Integer { ty: ScalarType::Usize, value }, Expression::Binding { id: fd },
        rest @ ..] = arguments
    else {
        return Err(invalid("scoped ABI comparison requires ordered direct byte-transfer operands"));
    };
    use AbiOperand::{CStringAddress, SignExtendI32, Word, ZeroExtendU16, ZeroExtendU32};
    use BodyType::{Scalar, ScopedCString};
    use ScalarType::{I32, I64, U16, U32, U64};
    let descriptor: &[(BodyType, AbiOperand)] = match value.as_str() {
        "2" => &[(ScopedCString, CStringAddress), (Scalar(I32), SignExtendI32), (Scalar(U16), ZeroExtendU16)],
        "3" => &[(Scalar(U32), ZeroExtendU32)],
        "4" => &[(ScopedCString, CStringAddress), (BodyType::ScopedStatOutput, AbiOperand::StatOutputAddress)],
        "5" => &[(Scalar(U32), ZeroExtendU32), (BodyType::ScopedStatOutput, AbiOperand::StatOutputAddress)],
        "8" => &[(Scalar(U32), ZeroExtendU32), (Scalar(I64), Word), (Scalar(U32), ZeroExtendU32)],
        // Typed proposals still need exact registry correspondence at every use.
        "32" | "74" => &[(Scalar(U32), ZeroExtendU32)],
        "77" => &[(Scalar(U32), ZeroExtendU32), (Scalar(I64), Word)],
        "91" => &[(Scalar(U32), ZeroExtendU32), (Scalar(U16), ZeroExtendU16)],
        "292" => &[(Scalar(U32), ZeroExtendU32), (Scalar(U32), ZeroExtendU32), (Scalar(I32), SignExtendI32)],
        "72" => &[(Scalar(U32), ZeroExtendU32), (Scalar(U32), ZeroExtendU32), (Scalar(U64), Word)],
        "257" => &[(Scalar(I32), SignExtendI32), (ScopedCString, CStringAddress),
            (Scalar(I32), SignExtendI32), (Scalar(U16), ZeroExtendU16)],
        _ => &[],
    };
    if !descriptor.is_empty() {
        let (parameters, words): (Vec<_>, Vec<_>) = descriptor.iter().cloned().unzip();
        let mut expected = [Word; 7];
        expected[1..1 + words.len()].copy_from_slice(&words);
        let extra = parameters.len() - 1;
        if *fd != 0 || body.parameters != parameters || *abi_operands != expected
            || rest.len() != 5
            || !rest[..extra].iter().enumerate().all(|(slot, expr)|
                matches!(expr, Expression::Binding { id } if *id == slot as u32 + 1))
            || !rest[extra..].iter().all(|expr|
                matches!(expr, Expression::Integer { ty: ScalarType::Usize, value } if value == "0"))
        {
            return Err(invalid("scoped ABI descriptor call differs from the exact prototype or operands"));
        }
        return Ok(());
    }
    if body.parameters.contains(&BodyType::ScopedStatOutput) {
        return Err(invalid("fixed stat output cannot be used in a dynamic transfer"));
    }
    let [Expression::Binding { id: buffer }, Expression::Binding { id: count }, padding @ ..] = rest else {
        return Err(invalid("scoped ABI comparison requires ordered direct byte-transfer operands"));
    };
    let role = match value.as_str() {
        "0" => BorrowRole::Exclusive,
        "1" => BorrowRole::Shared,
        _ => return Err(invalid("scoped ABI comparison requires a returning read or write")),
    };
    if *abi_operands != [
        AbiOperand::Word, AbiOperand::ZeroExtendU32, AbiOperand::BufferAddress { extent_operand: 3, role },
        AbiOperand::Word, AbiOperand::Word, AbiOperand::Word, AbiOperand::Word,
    ] || padding.len() != 3
        || !padding.iter().all(|operand| matches!(operand, Expression::Integer { ty: ScalarType::Usize, value } if value == "0"))
        || body.parameters.get(*fd as usize) != Some(&BodyType::Scalar(ScalarType::U32))
        || body.parameters.get(*count as usize) != Some(&BodyType::Scalar(ScalarType::Usize))
        || body.parameters.get(*buffer as usize) != Some(&BodyType::DependentBytes { extent_parameter: *count, role })
    {
        return Err(invalid("scoped ABI comparison differs from the exact buffer extent or word types"));
    }
    Ok(())
}

/// Bind a decoded body to the caller and the exact signatures authorized
/// by its resolved package references. The resolver validates that the
/// signatures it returns belong to the requested references in the SPG.
pub fn check_prototypes(
    body: &ScalarBody, caller: &FunctionSignature,
    resolve: impl FnMut(&PackageCall) -> Result<FunctionSignature>,
) -> Result<()> {
    call_sites(body, caller, resolve).map(|_| ())
}

/// Derive pending call obligations from a decoded body in branch order.
/// The resolver authenticates each retained signature against the SPG.
pub fn call_sites(
    body: &ScalarBody, caller: &FunctionSignature,
    mut resolve: impl FnMut(&PackageCall) -> Result<FunctionSignature>,
) -> Result<Vec<CallSite>> {
    let caller = prototype(caller)?.ok_or_else(|| invalid("unsupported dependent caller prototype"))?;
    if body.parameters != caller.parameters || body.result != BodyType::Scalar(caller.result) {
        return Err(invalid("dependent caller differs from its resolved prototype"));
    }
    let mut sites = Vec::new();
    validate_with(body, &mut |call| {
        let callee = prototype(&resolve(call.reference)?)?.ok_or_else(|| invalid("unsupported dependent callee prototype"))?;
        if call.parameters != callee.parameters || call.result != callee.result {
            return Err(invalid("dependent call differs from its resolved prototype"));
        }
        sites.push(call.site()?);
        Ok(())
    })?;
    Ok(sites)
}

/// Replay the ordered occurrences of an already authenticated body.
/// This structural projection does not resolve or authorize package references.
pub fn call_sites_from_body(body: &ScalarBody) -> Result<Vec<CallSite>> {
    let mut sites = Vec::new();
    validate_with(body, &mut |call| {
        sites.push(call.site()?);
        Ok(())
    })?;
    Ok(sites)
}

/// The call data that passed structural and loan validation.
struct CheckedCall<'a> {
    reference: &'a PackageCall,
    parameters: &'a [BodyType],
    result: ScalarType,
    slots: &'a [Option<usize>],
    loans: &'a [DependentByteBuffer],
    path: &'a [BranchCondition],
}

impl CheckedCall<'_> {
    /// Substitute the ordered operand slots into the callee's loans.
    fn site(&self) -> Result<CallSite> {
        let arguments = self.slots.iter().copied().collect::<Option<Vec<_>>>()
            .ok_or_else(|| invalid("dependent call requires direct parameter operands"))?;
        let extents = self.loans.iter().copied().map(|loan| extent_obligation(loan, &arguments))
            .collect::<Result<Vec<_>>>()?;
        Ok(CallSite {
            path_conditions: self.path.to_vec(),
            requirement: self.reference.clone(),
            argument_parameters: arguments,
            extent_obligations: extents,
        })
    }
}

/// Apply structural typing and, when supplied, resolved prototype checks.
fn validate_with(
    body: &ScalarBody, check: &mut impl FnMut(CheckedCall<'_>) -> Result<()>,
) -> Result<()> {
    if body.parameters.iter().any(|ty| matches!(ty, BodyType::ScopedCString | BodyType::ScopedStatOutput)) || matches!(body.result, BodyType::ScopedCString | BodyType::ScopedStatOutput) {
        return Err(invalid("scoped CString requires an exact returning ABI call"));
    }
    let BodyType::Scalar(result) = body.result else {
        return Err(invalid("dependent call comparison requires a scalar result"));
    };
    if body.callable_form != ScalarCallableForm::Ordinary || body.callable_kind != ScalarCallableKind::Synchronous {
        return Err(invalid("dependent call comparison requires an ordinary synchronous body"));
    }
    let caller = loans(&body.parameters)?;
    validate_branch(&body.statements, &body.parameters, result, &caller, &mut Vec::new(), check)
}

/// Type-check the condition or the exact returning call at the end of an arm.
fn validate_branch(
    statements: &[Statement], parameters: &[BodyType], result: ScalarType, caller: &[DependentByteBuffer],
    path: &mut Vec<BranchCondition>, check: &mut impl FnMut(CheckedCall<'_>) -> Result<()>,
) -> Result<()> {
    match statements {
        [Statement::If { condition, then_branch, else_branch }] => {
            let condition = match condition {
                Expression::Bool { value } => BooleanOperand::Literal(*value),
                Expression::Binding { id } if parameters.get(*id as usize) == Some(&BodyType::Scalar(ScalarType::Bool)) =>
                    BooleanOperand::Parameter(*id as usize),
                _ => return Err(invalid("dependent call branch requires a Boolean operand")),
            };
            path.push(BranchCondition { condition, expected: true });
            validate_branch(then_branch, parameters, result, caller, path, check)?;
            path.pop();
            path.push(BranchCondition { condition, expected: false });
            validate_branch(else_branch, parameters, result, caller, path, check)?;
            path.pop();
            Ok(())
        }
        [Statement::Return { value: Expression::PackageCall {
            reference, signature: PackageCallSignature::Dependent { dependent_parameters, result: returned }, arguments,
        } }] => {
            reference.validate()?;
            if reference.required_interface_hash != crate::semantic_identity::interface_hash(
                &reference.qualified_interface, &reference.required_contract_hash, &reference.function_signature_hash,
            )? {
                return Err(invalid("dependent call requires its exact retained interface"));
            }
            if returned != &result || arguments.len() != dependent_parameters.len() {
                return Err(invalid("dependent call argument or result shape differs"));
            }
            let callee = loans(dependent_parameters)?;
            let slots = arguments.iter().zip(dependent_parameters).map(|(argument, formal)| {
                let Expression::Binding { id } = argument else {
                    return Err(invalid("dependent call requires direct parameter operands"));
                };
                let id = *id as usize;
                let actual = parameters.get(id).ok_or_else(|| invalid("dependent call parameter is out of scope"))?;
                if matches!(formal, BodyType::Scalar(_)) && formal != actual {
                    return Err(invalid("dependent call value operand type differs"));
                }
                Ok(Some(id))
            }).collect::<Result<Vec<_>>>()?;
            check_forwarded_byte_buffers(caller, &callee, &slots)?;
            check(CheckedCall {
                reference, parameters: dependent_parameters, result: *returned,
                slots: &slots, loans: &callee, path,
            })
        }
        _ => Err(invalid("dependent call body requires a returning call on every path")),
    }
}

/// Identify the restricted returning ABI form after canonical body validation.
pub fn scoped_abi_reference(ast: &Value) -> Option<&Value> {
    let tail = &ast["body"]["statements"][0]["value"];
    (tail["kind"] == "package_call" && tail["signature"].get("abi_operands").is_some())
        .then_some(&tail["reference"])
}

/// Admit only the restricted ABI form, whose provider is checked separately.
pub(crate) fn check_admission(function: &crate::semantic_identity::SemanticFunction) -> Result<()> {
    let ast = &function.canonical_body;
    if scoped_abi_reference(ast).is_some() {
        let expected = match ast["body"]["statements"][0]["value"]["arguments"][0]["value"].as_str() {
            Some("4") => Some("c34b83bd8c36d3c5d07e0a045714fb7510eff7fcfaa5fa97a0d8e31a37616c8c"),
            Some("5") => Some("a0515dde50c8f1bc9f4425141dadc35f776634d9ee41ef036a79560bfa07e2f5"),
            _ => None,
        };
        if expected.is_some_and(|pin| pin != function.impl_hash) {
            return Err(invalid("fixed Linux stat output requires the exact reviewed function"));
        }
    }
    if scoped_abi_reference(ast).is_some()
        && ast["body"]["statements"][0]["value"]["arguments"][0]["value"] == "8"
        && (function.impl_hash != "29329a0a8524261b263cb27e7a73a677df4ca9737f88d02dc1a97ac951e9482f"
            || function.body_hash != "59f85c80ec89074f4f1fc83ecef8f890a4285d5714a0f8d659c68f3c45e6a5fc"
            || function.function_signature_hash != "68bab3ae71ec76c8a61fdb25956a2e124c949cd0756eb23f5f2c41994da85d3f"
            || function.provided_contract_hash != "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
            || (function.arch.as_str(), function.os.as_str()) != ("x86_64", "linux"))
    {
        return Err(invalid("scoped Linux lseek ABI requires the exact reviewed function"));
    }
    let dependent = ast["body"]["parameters"].as_array().into_iter().flatten().filter_map(Value::as_str)
        .any(|name| name.starts_with("ReadBuffer<") || name.starts_with("WriteBuffer<") || matches!(name, "ScopedCString" | "ScopedStatOutput"));
    if dependent {
        if scoped_abi_reference(ast).is_some() {
            return Ok(());
        }
        return Err(invalid("dependent package-call bodies require checked extent, outcome and frame evidence"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::canonical_ast::{decode_body, encode_body};
    use crate::semantic_identity::{body_hash, SemanticFunction};

    #[test]
    fn scoped_lseek_comparison_requires_the_full_signed_offset_word() {
        let contract = "cd".repeat(32);
        let builtin_signature = "ab".repeat(32);
        let interface = crate::semantic_identity::interface_hash("builtin.syscall", &contract, &builtin_signature).unwrap();
        let ast = json!({"encoding_version": 1, "body": {
            "parameters": ["u32", "i64", "u32"], "result": "i64",
            "statements": [{"kind": "return", "value": {
                "kind": "package_call",
                "reference": {
                    "package_slot": "builtin", "qualified_interface": "builtin.syscall",
                    "required_interface_hash": interface, "required_contract_hash": contract,
                    "function_signature_hash": builtin_signature,
                },
                "signature": {"abi_operands": [
                    {"kind": "word"}, {"kind": "zero_extend_u32"}, {"kind": "word"},
                    {"kind": "zero_extend_u32"}, {"kind": "word"}, {"kind": "word"}, {"kind": "word"},
                ], "result": "i64"},
                "arguments": [{"kind": "integer", "ty": "usize", "value": "8"},
                    {"kind": "binding", "id": 0}, {"kind": "binding", "id": 1}, {"kind": "binding", "id": 2},
                    {"kind": "integer", "ty": "usize", "value": "0"},
                    {"kind": "integer", "ty": "usize", "value": "0"},
                    {"kind": "integer", "ty": "usize", "value": "0"}],
            }}],
        }});
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        for (pointer, wrong) in [
            ("/body/parameters/1", json!("u64")),
            ("/body/parameters/1", json!("i32")),
            ("/body/parameters/2", json!("i64")),
            ("/body/statements/0/value/arguments/0/value", json!("72")),
            ("/body/statements/0/value/arguments/3/id", json!(0)),
            ("/body/statements/0/value/arguments/4/value", json!("1")),
            ("/body/statements/0/value/arguments/5/value", json!("1")),
            ("/body/statements/0/value/arguments/6/value", json!("1")),
            ("/body/statements/0/value/signature/abi_operands/2/kind", json!("sign_extend_i32")),
        ] {
            let mut changed = ast.clone();
            *changed.pointer_mut(pointer).unwrap() = wrong;
            assert!(body_hash(&changed).is_err(), "accepted changed seek field {pointer}");
        }
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let function = SemanticFunction::new(&"de".repeat(32), ast, &contract, "x86_64", "linux").unwrap();
        let row = serde_json::to_value(&function).unwrap();
        for published in [false, true] {
            let refused = crate::check_semantic_record(crate::WireProfile::Unified, &manifest,
                "functions", &function.impl_hash, &row, published).unwrap_err();
            assert!(refused.to_string().contains("scoped Linux lseek ABI requires the exact reviewed function"));
        }

        let packet: serde_json::Value = serde_json::from_str(include_str!(
            "../../../reports/implementation-073-075-linux-lseek-review.json"
        )).unwrap();
        let wrapper = &packet["wrapper"];
        let signature = wrapper["signature_hash"].as_str().unwrap();
        let contract = wrapper["provided_contract_hash"].as_str().unwrap();
        let ast = &wrapper["ordinary"]["canonical_ast"];
        let exact = SemanticFunction::new(signature, ast.clone(), contract, "x86_64", "linux").unwrap();
        let exact_row = serde_json::to_value(&exact).unwrap();
        let wrong_contract = "cd".repeat(32);
        for published in [false, true] {
            crate::check_semantic_record(crate::WireProfile::Unified, &manifest,
                "functions", &exact.impl_hash, &exact_row, published).unwrap();
            for (contract, os) in [(contract, "windows"), (wrong_contract.as_str(), "linux")] {
                let admission = SemanticFunction::new(signature, ast.clone(), contract, "x86_64", os)
                    .and_then(|changed| {
                        let row = serde_json::to_value(&changed).unwrap();
                        crate::check_semantic_record(crate::WireProfile::Unified, &manifest,
                            "functions", &changed.impl_hash, &row, published)
                    });
                assert!(admission.is_err());
            }
        }
    }

    /// Check the independent wire shape and its published target restriction.
    #[test]
    fn scoped_abi_call_round_trips_only_on_linux_x86_64() {
        let contract = "cd".repeat(32);
        let builtin_signature = "ab".repeat(32);
        let interface = crate::semantic_identity::interface_hash("builtin.syscall", &contract, &builtin_signature).unwrap();
        let ast = json!({"encoding_version": 1, "body": {
            "parameters": ["u32", "WriteBuffer<2>", "usize"], "result": "i64",
            "statements": [{"kind": "return", "value": {
                "kind": "package_call", "reference": {
                    "package_slot": "builtin", "qualified_interface": "builtin.syscall",
                    "required_interface_hash": interface, "required_contract_hash": contract,
                    "function_signature_hash": builtin_signature,
                },
                "signature": {"abi_operands": [
                    {"kind": "word"}, {"kind": "zero_extend_u32"},
                    {"kind": "buffer_address", "extent_operand": 3, "role": "exclusive"},
                    {"kind": "word"}, {"kind": "word"}, {"kind": "word"}, {"kind": "word"},
                ], "result": "i64"},
                "arguments": [{"kind": "integer", "ty": "usize", "value": "0"},
                    {"kind": "binding", "id": 0}, {"kind": "binding", "id": 1}, {"kind": "binding", "id": 2},
                    {"kind": "integer", "ty": "usize", "value": "0"},
                    {"kind": "integer", "ty": "usize", "value": "0"},
                    {"kind": "integer", "ty": "usize", "value": "0"}],
            }}],
        }});
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let mut escaping = ast.clone();
        escaping["body"]["parameters"][1] = json!("usize");
        assert!(body_hash(&escaping).is_err());
        let mut dirty_padding = ast.clone();
        dirty_padding["body"]["statements"][0]["value"]["arguments"][6]["value"] = json!("1");
        assert!(body_hash(&dirty_padding).is_err());
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let function = SemanticFunction::new(&"de".repeat(32), ast.clone(), &contract, "x86_64", "linux").unwrap();
        let row = serde_json::to_value(&function).unwrap();
        crate::check_semantic_record(crate::WireProfile::Unified, &manifest,
            "functions", &function.impl_hash, &row, false).unwrap();
        crate::check_semantic_record(crate::WireProfile::Unified, &manifest,
            "functions", &function.impl_hash, &row, true).unwrap();
        let wrong_target = SemanticFunction::new(&"de".repeat(32), ast, &contract, "aarch64", "macos").unwrap();
        let row = serde_json::to_value(&wrong_target).unwrap();
        let refused = crate::check_semantic_record(crate::WireProfile::Unified, &manifest,
            "functions", &wrong_target.impl_hash, &row, true).unwrap_err();
        assert!(refused.to_string().contains("Linux x86-64"), "{refused}");
    }

    /// The independently encoded vector keeps ordinary branches and positional loans.
    #[test]
    fn dependent_calls_round_trip_without_admitting_functions() {
        let leaf = json!({"kind":"return","value":{
            "kind":"package_call",
            "reference":{
                "package_slot":"io", "qualified_interface":"io.transfer",
                "required_contract_hash":"cd".repeat(32), "function_signature_hash":"ab".repeat(32),
                "required_interface_hash":"ce3dde9afbb03e1e2dda801e2a0a4320c08e9055bf19f0076f3ea6ce5dd3d348",
            },
            "signature":{"dependent_parameters":["u32","WriteBuffer<2>","usize"],"result":"i64"},
            "arguments":[{"kind":"binding","id":2},{"kind":"binding","id":0},{"kind":"binding","id":1}],
        }});
        let ast = json!({"encoding_version":1,"body":{
            "parameters":["WriteBuffer<1>","usize","u32","bool"], "result":"i64",
            "statements":[{"kind":"if","condition":{"kind":"binding","id":3},"then_branch":[leaf],"else_branch":[leaf]}],
        }});
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // Python json.dumps(sort_keys=True, separators=(",", ":")), then
        // SHA-256 prefixed with llmlang-semantic-ast/v1 and a NUL.
        assert_eq!(body_hash(&ast).unwrap(), "c2bb12a44ce65de6bb80dbcbb4674e1ff11cda66a5127c5b21ab4c0576096212");

        let mut wrong_extent = ast.clone();
        wrong_extent["body"]["parameters"].as_array_mut().unwrap().push(json!("usize"));
        wrong_extent["body"]["statements"][0]["else_branch"][0]["value"]["arguments"][2]["id"] = json!(4);
        assert!(body_hash(&wrong_extent).is_err());
        let mut wrong_access = ast.clone();
        wrong_access["body"]["statements"][0]["else_branch"][0]["value"]["signature"]["dependent_parameters"][1] = json!("ReadBuffer<2>");
        assert!(body_hash(&wrong_access).is_err());
        let mut repeated_loan = ast.clone();
        let call = &mut repeated_loan["body"]["statements"][0]["else_branch"][0]["value"];
        call["signature"]["dependent_parameters"].as_array_mut().unwrap().push(json!("WriteBuffer<2>"));
        call["arguments"].as_array_mut().unwrap().push(json!({"kind":"binding","id":0}));
        let error = body_hash(&repeated_loan).unwrap_err();
        assert!(error.to_string().contains("cannot be forwarded twice"));
        let mut noncanonical = ast.clone();
        noncanonical["body"]["parameters"][0] = json!("WriteBuffer<01>");
        assert!(body_hash(&noncanonical).is_err());
        let mut wrong_guard = ast.clone();
        wrong_guard["body"]["statements"][0]["condition"]["id"] = json!(1);
        assert!(body_hash(&wrong_guard).is_err());

        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let function = SemanticFunction::new(&"de".repeat(32), ast, &"cd".repeat(32), "x86_64", "linux").unwrap();
        let row = serde_json::to_value(&function).unwrap();
        for published in [false, true] {
            let error = crate::check_semantic_record(crate::WireProfile::Unified, &manifest,
                "functions", &function.impl_hash, &row, published).unwrap_err();
            assert!(error.to_string().contains("require checked extent, outcome and frame evidence"), "{error}");
        }
    }
}
