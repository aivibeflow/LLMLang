//! Shared typed projection for the closed ordinary Linux syscall tails.

use super::{
    dependent_call, syscall_adapter::SyscallTail, AbiOperand, AstEnvelope, BodyType, BorrowRole,
    Expression, PackageCall, PackageCallSignature, ScalarBody, ScalarType, Statement,
    AST_ENCODING_VERSION,
};
use crate::{invalid, FunctionSignature, Result};
use serde::Serialize;

/// Native operand source width used by the returning projection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Width {
    U16,
    U32,
    U64,
    #[serde(rename = "usize")]
    USize,
}

/// Canonical expressions have u32 bindings. The native correspondence
/// format uses u8 slots and rejects overflow at that boundary only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Operand<Slot = u8> {
    Literal {
        value: u16,
    },
    Unsigned {
        parameter: Slot,
        width: Width,
    },
    SignedI32 {
        parameter: Slot,
    },
    SignedI64 {
        parameter: Slot,
    },
    StatOutputAddress {
        parameter: Slot,
    },
    CStringAddress {
        parameter: Slot,
    },
    BufferAddress {
        parameter: Slot,
        extent_parameter: Slot,
        writable: bool,
    },
}

/// Admission policy for an existing Linux operation. Resolving the operand
/// layout never authorizes a primitive, its contract or its provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Transfer,
    Descriptor,
    Metadata,
    Seek,
    Scalar,
}

/// Required descriptor or buffer effect. The selected declaration
/// still needs independent contract and provider evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourcePolicy {
    Allocate,
    DuplicateByCommand,
    Release,
    /// Successful byte counts bound the only region that may change.
    ReturnedPrefix,
}

use BodyType::{DependentBytes, Scalar, ScopedCString};
use ScalarType::{I32, I64, U16, U32, U64, Usize};

/// The operands and effect required at a caller. No operation name, number
/// or implementation is selected until the declaration lookup succeeds.
#[derive(Clone, Copy)]
pub struct DescriptorUse {
    family: Family,
    policy: Option<ResourcePolicy>,
    parameters: &'static [BodyType],
}

/// The caller and the operation declaration use the same ordered ABI.
/// The extent is the USize parameter of the dependent byte region.
const fn transfer_layout(role: BorrowRole) -> [BodyType; 3] {
    [Scalar(U32), DependentBytes { extent_parameter: 2, role }, Scalar(Usize)]
}

static INPUT: [BodyType; 3] = transfer_layout(BorrowRole::Exclusive);
static OUTPUT: [BodyType; 3] = transfer_layout(BorrowRole::Shared);

impl DescriptorUse {
    pub const PATH_ALLOCATION: Self = Self {
        family: Family::Descriptor,
        policy: Some(ResourcePolicy::Allocate),
        parameters: &[Scalar(I32), ScopedCString, Scalar(I32), Scalar(U16)],
    };
    pub const PATH_METADATA: Self = Self {
        family: Family::Metadata,
        policy: None,
        parameters: &[ScopedCString, BodyType::ScopedStatOutput],
    };
    pub const DESCRIPTOR_METADATA: Self = Self {
        family: Family::Metadata,
        policy: None,
        parameters: &[Scalar(U32), BodyType::ScopedStatOutput],
    };
    pub const SEEK: Self = Self {
        family: Family::Seek,
        policy: None,
        parameters: &[Scalar(U32), Scalar(I64), Scalar(U32)],
    };
    pub const RELEASE: Self = Self {
        family: Family::Descriptor,
        policy: Some(ResourcePolicy::Release),
        parameters: &[Scalar(U32)],
    };
    pub const COMMAND: Self = Self {
        family: Family::Descriptor,
        policy: Some(ResourcePolicy::DuplicateByCommand),
        parameters: &[Scalar(U32), Scalar(U32), Scalar(U64)],
    };

    pub fn transfer(role: BorrowRole) -> Self {
        Self {
            family: Family::Transfer,
            policy: match role {
                BorrowRole::Exclusive => Some(ResourcePolicy::ReturnedPrefix),
                BorrowRole::Shared => None,
            },
            parameters: match role {
                BorrowRole::Exclusive => &INPUT,
                BorrowRole::Shared => &OUTPUT,
            },
        }
    }

    /// A caller may require a stronger frame than writable access alone.
    pub fn requires_returned_prefix(self) -> bool {
        self.policy == Some(ResourcePolicy::ReturnedPrefix)
    }

    pub fn operation(self) -> Result<(u16, &'static str)> {
        unique_operation(self.family, self.policy, self.parameters)
    }

    pub fn role(self) -> Result<&'static str> {
        Ok(self.operation()?.1)
    }

    /// Check a caller that passes the full declared transfer prototype in
    /// order. A differently bound wrapper requires its own caller mapping.
    pub fn ordered_transfer_loan(
        self,
        parameters: &[BodyType],
        words: &[Operand; 7],
    ) -> Result<crate::DependentByteBuffer> {
        if self.family != Family::Transfer || parameters != self.parameters {
            return Err(invalid("wrong descriptor transfer prototype"));
        }
        let Operand::Literal { value: number } = words[0] else {
            return Err(invalid("missing descriptor transfer number"));
        };
        unique_roles(declarations())?;
        let &(_, _, family, layout, policy) = lookup(number)?;
        if family != self.family || layout != parameters || policy != self.policy {
            return Err(invalid("descriptor transfer number has incompatible semantics"));
        }
        if ordered_operands(number, parameters)? != *words {
            return Err(invalid("changed ordered descriptor transfer operands"));
        }
        let loans = dependent_call::loans(parameters)?;
        let [loan] = loans.as_slice() else {
            return Err(invalid("expected one dependent transfer region"));
        };
        Ok(*loan)
    }

    /// Resolve an explicit reviewed interface. Unrelated declarations with
    /// the same operand types cannot redirect the call or make it ambiguous.
    pub fn reviewed_role(self, interface: &str) -> Option<&'static str> {
        let role = interface_role(interface, self.family)?;
        select_operation(declarations(), self.family, self.policy, self.parameters, Some(role))
            .ok().map(|(_, role)| role)
    }

    /// Bind both the qualified operation and its reviewed owner.
    pub fn call_role(self, call: &PackageCall) -> Result<&'static str> {
        self.reviewed_role(&call.qualified_interface)
            .filter(|role| crate::linux_review::matches(call, role))
            .ok_or_else(|| invalid("missing reviewed descriptor declaration"))
    }

    pub fn matches(self, call: &PackageCall) -> bool {
        self.call_role(call).is_ok()
    }

    /// Check the retained declaration independently of the provider proof.
    pub fn check_signature(self, package: &crate::Package, pin: &str) -> Result<()> {
        self.check_abi(&package.retained_function_signature(pin)?)
    }

    /// A detached package reference has no signature table. Verify its
    /// approved declaration under the same manifest as the stored caller.
    pub(super) fn check_detached(self, call: &PackageCall) -> Result<()> {
        let role = self.call_role(call)?;
        self.check_declaration(role, &call.function_signature_hash)
    }

    fn check_declaration(self, role: &str, pin: &str) -> Result<()> {
        let text = crate::linux_review::archive::selected()?.declaration(self.family, role, pin)?;
        self.check_preimage(pin, text)
    }

    fn check_preimage(self, pin: &str, text: &str) -> Result<()> {
        let signature = crate::resolve_function_signature(&super::file_acquisition::manifest(), pin, text)?;
        self.check_abi(&signature)
    }

    pub(crate) fn check_abi(self, signature: &FunctionSignature) -> Result<()> {
        let prototype = dependent_call::scoped_abi_prototype(signature)?;
        if !prototype.is_some_and(|p| p.result == I64 && p.parameters == self.parameters) {
            return Err(invalid("descriptor signature differs from the required scoped ABI"));
        }
        Ok(())
    }
}

#[test]
fn detached_signatures_bind_the_complete_text_and_ordered_abi() -> Result<()> {
    let manifest = super::file_acquisition::manifest();
    let required = DescriptorUse::transfer(BorrowRole::Shared);
    let alternate = "(slot: U32, payload: ReadBuffer<extent>, extent: USize) -> I64";
    let pin = crate::signature::digest(&manifest, alternate);
    required.check_preimage(&pin, alternate)?;
    assert!(required.check_preimage(&pin, &alternate.replace("slot", "port")).is_err());
    assert!(DescriptorUse::transfer(BorrowRole::Exclusive).check_preimage(&pin, alternate).is_err());
    assert!(required.check_declaration(required.role()?, &pin).is_err());
    let signature = crate::resolve_function_signature(&manifest, &pin, alternate)?;
    signature.check_descriptor_transfer(crate::ByteBufferAccess::Read)?;
    for field in ["safety", "callable_kind", "type_parameters"] {
        let mut changed = signature.clone();
        changed.typed[field] = serde_json::Value::Null;
        assert!(changed.check_descriptor_transfer(crate::ByteBufferAccess::Read).is_err());
    }
    Ok(())
}

type Declaration = (u16, &'static str, Family, &'static [BodyType], Option<ResourcePolicy>);

fn declarations() -> &'static [Declaration] {
    use BodyType::ScopedStatOutput;
    const LINUX: &[Declaration] = &[
        (0, "read", Family::Transfer, &INPUT, Some(ResourcePolicy::ReturnedPrefix)),
        (1, "write", Family::Transfer, &OUTPUT, None),
        (
            2, "open",
            Family::Descriptor,
            &[ScopedCString, Scalar(I32), Scalar(U16)],
            None,
        ),
        (3, "close", Family::Descriptor, &[Scalar(U32)], Some(ResourcePolicy::Release)),
        (4, "stat", Family::Metadata, &[ScopedCString, ScopedStatOutput], None),
        (5, "fstat", Family::Metadata, &[Scalar(U32), ScopedStatOutput], None),
        (8, "lseek", Family::Seek, &[Scalar(U32), Scalar(I64), Scalar(U32)], None),
        (32, "dup", Family::Scalar, &[Scalar(U32)], None),
        (
            72, "fcntl",
            Family::Descriptor,
            &[Scalar(U32), Scalar(U32), Scalar(U64)],
            Some(ResourcePolicy::DuplicateByCommand),
        ),
        (74, "fsync", Family::Scalar, &[Scalar(U32)], None),
        (77, "ftruncate", Family::Scalar, &[Scalar(U32), Scalar(I64)], None),
        (91, "fchmod", Family::Scalar, &[Scalar(U32), Scalar(U16)], None),
        (
            257, "openat",
            Family::Descriptor,
            &[Scalar(I32), ScopedCString, Scalar(I32), Scalar(U16)],
            Some(ResourcePolicy::Allocate),
        ),
        (
            292, "dup3",
            Family::Scalar,
            &[Scalar(U32), Scalar(U32), Scalar(I32)],
            None,
        ),
    ];
    LINUX
}

/// Expose the same target roles and effects to result checking without
/// reconstructing operation numbers from a second wrapper inventory.
pub fn operation_policies() -> impl Iterator<Item = (u16, &'static str, Family, Option<ResourcePolicy>)> {
    declarations().iter().map(|&(number, role, family, _, policy)| (number, role, family, policy))
}

/// A review must cover every declared operation exactly once. Neither an
/// ambiguous number nor two declarations sharing a role can identify a pin.
pub(crate) fn review_roles() -> Result<Vec<&'static str>> {
    unique_roles(declarations())
}

fn unique_roles(entries: &[Declaration]) -> Result<Vec<&'static str>> {
    let mut numbers = std::collections::BTreeSet::new();
    let mut roles = std::collections::BTreeSet::new();
    for &(number, role, family, parameters, policy) in entries {
        match (family, policy) {
            (_, None) => {}
            (Family::Transfer, Some(ResourcePolicy::ReturnedPrefix)) => {
                let loans = dependent_call::loans(parameters)?;
                if !matches!(loans.as_slice(), [loan] if loan.access == crate::ByteBufferAccess::Write) {
                    return Err(invalid("returned prefix requires one writable dependent buffer"));
                }
            }
            (Family::Descriptor, Some(ResourcePolicy::Allocate | ResourcePolicy::Release
                | ResourcePolicy::DuplicateByCommand)) => {}
            _ => return Err(invalid("resource effect incompatible with operation family")),
        }
        if role.is_empty() || !numbers.insert(number) || !roles.insert(role) {
            return Err(invalid("invalid or ambiguous scoped syscall declaration"));
        }
    }
    Ok(roles.into_iter().collect())
}

#[test]
fn review_requires_distinct_roles_and_numbers() {
    let entry = (721, "probe", Family::Scalar, &[] as &[BodyType], None);
    let other = (722, "alternate", Family::Scalar, &[] as &[BodyType], None);
    assert_eq!(unique_roles(&[entry, other]).unwrap(), ["alternate", "probe"]);
    assert!(unique_roles(&[entry, (721, "alternate", Family::Scalar, &[], None)]).is_err());
    assert!(unique_roles(&[entry, (722, "probe", Family::Scalar, &[], None)]).is_err());
}

/// Resolve a required effect and complete parameter layout. No interface
/// or implementation is authorized by this lookup. Ambiguous declarations
/// require an explicit selection, even when their ABI is identical.
pub fn unique_operation(
    family: Family,
    policy: Option<ResourcePolicy>,
    parameters: &[BodyType],
) -> Result<(u16, &'static str)> {
    select_operation(declarations(), family, policy, parameters, None)
}

fn select_operation(
    entries: &[Declaration],
    family: Family,
    policy: Option<ResourcePolicy>,
    parameters: &[BodyType],
    role: Option<&str>,
) -> Result<(u16, &'static str)> {
    unique_roles(entries)?;
    let mut matching = entries.iter().filter(|entry| {
        role.is_none_or(|name| entry.1 == name)
            && entry.2 == family && entry.4 == policy && entry.3 == parameters
    });
    let entry = matching.next().ok_or_else(|| invalid("missing scoped operation"))?;
    if matching.next().is_some() {
        return Err(invalid("ambiguous scoped operation"));
    }
    Ok((entry.0, entry.1))
}

#[test]
fn operation_selection_requires_unambiguous_policy_and_exact_layout() {
    const FD: &[BodyType] = &[BodyType::Scalar(ScalarType::U32)];
    let unrelated = DescriptorUse { policy: None, ..DescriptorUse::RELEASE };
    assert!(unrelated.operation().is_err());
    let release = Some(ResourcePolicy::Release);
    let a = (831, "retire", Family::Descriptor, FD, release);
    let b = (832, "inspect", Family::Descriptor, FD, None);
    let c = (833, "consume", Family::Descriptor, FD, release);
    let select = |entries: &[Declaration]| select_operation(entries, Family::Descriptor, release, FD, None);
    assert_eq!(select(&[b, a]).unwrap(), (831, "retire"));
    assert_eq!(select(&[c, b]).unwrap(), (833, "consume"));
    assert!(select(&[a, c]).is_err());
    let explicit = |entries: &[Declaration], role: &str| {
        select_operation(entries, Family::Descriptor, release, FD, Some(role))
    };
    assert_eq!(explicit(&[b, c, a], "retire").unwrap(), (831, "retire"));
    assert_eq!(explicit(&[a, b, c], "consume").unwrap(), (833, "consume"));
    assert!(explicit(&[a, b], "inspect").is_err());
    assert!(explicit(&[a, c], "absent").is_err());
    assert!(explicit(&[a, a], "retire").is_err());
    assert!(select_operation(&[a, c], Family::Descriptor, release, &[], Some("retire")).is_err());
    assert!(select(&[b]).is_err());
    assert!(select_operation(&[a], Family::Descriptor, release, &[], None).is_err());
    assert!(select_operation(&[b], Family::Scalar, None, FD, None).is_err());
}

/// Arguments in call order, excluding the number and trailing zero words.
/// Extent positions refer to this list, not to registers or caller bindings.
pub fn declaration(number: u16) -> Result<(&'static str, Family, &'static [BodyType])> {
    let &(_, role, family, parameters, _) = lookup(number)?;
    Ok((role, family, parameters))
}

fn lookup(number: u16) -> Result<&'static Declaration> {
    let mut matches = declarations().iter().filter(|entry| entry.0 == number);
    let entry = matches.next().ok_or_else(|| invalid("unsupported scoped syscall number"))?;
    if matches.next().is_some() {
        return Err(invalid("ambiguous scoped syscall number"));
    }
    Ok(entry)
}

/// Recover the declared role only from the selected provider and requested family.
pub fn interface_role(interface: &str, family: Family) -> Option<&'static str> {
    let (owner, role) = interface.rsplit_once('.')?;
    let review = crate::linux_review::selected().ok()?;
    if owner != review.descriptor.owner || !review.descriptor.implementations.contains_key(role) {
        return None;
    }
    let mut candidates = declarations().iter().filter(|entry| entry.1 == role && entry.2 == family);
    let declared = candidates.next()?.1;
    candidates.next().is_none().then_some(declared)
}

/// Only a declared success frame may refine a writable byte count.
/// An absent, ambiguous or mismatched declaration grants no frame.
pub fn returned_prefix(number: u16, role: &str) -> bool {
    prefix_in(declarations(), number, role)
}

fn prefix_in(entries: &[Declaration], number: u16, role: &str) -> bool {
    unique_roles(entries).is_ok() && entries.iter().any(|entry| {
        entry.0 == number && entry.1 == role && entry.2 == Family::Transfer
            && entry.4 == Some(ResourcePolicy::ReturnedPrefix)
    })
}

#[test]
fn writable_abi_alone_cannot_authorize_a_success_frame() {
    let policy = Some(ResourcePolicy::ReturnedPrefix);
    let scoped: Declaration = (913, "receive", Family::Transfer, &INPUT, policy);
    let other: Declaration = (914, "overwrite", Family::Transfer, &INPUT, None);
    let entries = [scoped, other];
    assert!(prefix_in(&entries, 913, "receive"));
    assert!(!prefix_in(&entries, 914, "overwrite"));
    assert!(!prefix_in(&entries, 913, "overwrite"));
    assert!(!prefix_in(&[scoped, scoped], 913, "receive"));
    assert!(unique_roles(&[(915, "send", Family::Transfer, &OUTPUT, policy)]).is_err());
    assert!(unique_roles(&[(916, "release", Family::Descriptor, &INPUT, policy)]).is_err());
    assert_eq!(select_operation(&entries, Family::Transfer, policy, &INPUT, None).unwrap(), (913, "receive"));
}

/// Require both identities from the recorded catalog entry.
pub fn resource_policy(number: u16, role: &str) -> Option<ResourcePolicy> {
    let &(_, declared, Family::Descriptor, _, policy) = lookup(number).ok()? else {
        return None;
    };
    policy.filter(|_| role == declared)
}

#[test]
fn resource_policy_binds_number_and_role_and_requires_explicit_scope() {
    use ResourcePolicy::*;
    assert_eq!(resource_policy(257, "openat"), Some(Allocate));
    assert_eq!(resource_policy(72, "fcntl"), Some(DuplicateByCommand));
    assert_eq!(resource_policy(3, "close"), Some(Release));
    for (number, role) in [(2, "open"), (32, "dup"), (257, "close"), (3, "openat")] {
        assert_eq!(resource_policy(number, role), None);
    }
    assert!(unique_roles(&[(721, "probe", Family::Scalar, &[], Some(Release))]).is_err());
}

pub fn family(number: u16) -> Option<Family> {
    declaration(number).ok().map(|(_, family, _)| family)
}

/// Resolve the semantic role from the checked syscall number, independently
/// of interface names and provider aliases.
pub fn role(number: u16) -> Option<&'static str> {
    declaration(number).ok().map(|(role, _, _)| role)
}

/// Project declaration-order arguments into the complete native word vector.
pub(super) fn ordered_operands(number: u16, parameters: &[BodyType]) -> Result<[Operand; 7]> {
    let bindings: Vec<_> = (0..parameters.len() as u32).collect();
    bind(number, parameters, &bindings)
}

/// Resolve the declaration in caller parameter space. Only the ordinary
/// transfer comparison allows extra parameters and reordered bindings.
fn bind<Slot: TryFrom<u32> + Copy>(
    number: u16,
    parameters: &[BodyType],
    bindings: &[u32],
) -> Result<[Operand<Slot>; 7]> {
    let (_, family, required) = declaration(number)?;
    if required.len() > 6 || required.len() != bindings.len() {
        return Err(invalid(
            "scoped syscall argument count differs from its prototype",
        ));
    }
    if family == Family::Transfer {
        // Includes unused loans, even if the call itself has a valid count.
        dependent_call::loans(parameters)?;
    } else if parameters.len() != required.len()
        || !bindings.iter().copied().eq(0..required.len() as u32)
    {
        return Err(invalid(
            "scoped ABI descriptor requires its exact ordered parameters",
        ));
    }

    let mut words = [Operand::Literal { value: 0 }; 7];
    words[0] = Operand::Literal { value: number };
    for ((slot, ty), &binding) in words[1..].iter_mut().zip(required).zip(bindings) {
        let expected = match ty {
            BodyType::DependentBytes {
                extent_parameter,
                role,
            } => BodyType::DependentBytes {
                extent_parameter: *bindings
                    .get(*extent_parameter as usize)
                    .ok_or_else(|| invalid("missing scoped extent operand"))?,
                role: *role,
            },
            other => other.clone(),
        };
        if parameters.get(binding as usize) != Some(&expected) {
            return Err(invalid(
                "scoped ABI comparison differs from the exact buffer extent or word types",
            ));
        }
        let parameter =
            Slot::try_from(binding).map_err(|_| invalid("scoped operand exceeds binding range"))?;
        *slot = match expected {
            BodyType::DependentBytes {
                extent_parameter,
                role,
            } => Operand::BufferAddress {
                parameter,
                extent_parameter: Slot::try_from(extent_parameter)
                    .map_err(|_| invalid("scoped ABI extent exceeds binding range"))?,
                writable: role == BorrowRole::Exclusive,
            },
            BodyType::ScopedStatOutput => Operand::StatOutputAddress { parameter },
            BodyType::ScopedCString => Operand::CStringAddress { parameter },
            BodyType::Scalar(ScalarType::I32) => Operand::SignedI32 { parameter },
            BodyType::Scalar(ScalarType::I64) => Operand::SignedI64 { parameter },
            BodyType::Scalar(kind) => {
                let width = match kind {
                    ScalarType::U16 => Width::U16,
                    ScalarType::U32 => Width::U32,
                    ScalarType::U64 => Width::U64,
                    ScalarType::Usize => Width::USize,
                    _ => return Err(invalid("unsupported scoped ABI scalar")),
                };
                Operand::Unsigned { parameter, width }
            }
            _ => return Err(invalid("unsupported scoped ABI operand type")),
        };
    }
    Ok(words)
}

fn lower<Slot: Into<u32> + Copy + Eq>(
    operands: &[Operand<Slot>; 7],
) -> Result<([AbiOperand; 7], Vec<Expression>)> {
    let mut adaptations = [AbiOperand::Word; 7];
    let mut arguments = Vec::with_capacity(adaptations.len());
    for (adaptation, operand) in adaptations.iter_mut().zip(operands.iter().copied()) {
        let (parameter, mode) = match operand {
            Operand::Literal { value } => {
                arguments.push(Expression::Integer {
                    ty: ScalarType::Usize,
                    value: value.to_string(),
                });
                continue;
            }
            Operand::Unsigned { parameter, width } => (
                parameter,
                match width {
                    Width::U16 => AbiOperand::ZeroExtendU16,
                    Width::U32 => AbiOperand::ZeroExtendU32,
                    Width::U64 | Width::USize => AbiOperand::Word,
                },
            ),
            Operand::SignedI32 { parameter } => (parameter, AbiOperand::SignExtendI32),
            Operand::SignedI64 { parameter } => (parameter, AbiOperand::Word),
            Operand::StatOutputAddress { parameter } => (parameter, AbiOperand::StatOutputAddress),
            Operand::CStringAddress { parameter } => (parameter, AbiOperand::CStringAddress),
            Operand::BufferAddress {
                parameter,
                extent_parameter,
                writable,
            } => {
                let extent = Operand::Unsigned {
                    parameter: extent_parameter,
                    width: Width::USize,
                };
                let mut positions = operands
                    .iter()
                    .enumerate()
                    .filter(|(_, word)| **word == extent);
                let Some((position, _)) = positions.next() else {
                    return Err(invalid(
                        "ordinary byte-transfer address has a different count operand",
                    ));
                };
                if positions.next().is_some() {
                    return Err(invalid("ambiguous scoped buffer count operand"));
                }
                let role = if writable {
                    BorrowRole::Exclusive
                } else {
                    BorrowRole::Shared
                };
                (
                    parameter,
                    AbiOperand::BufferAddress {
                        extent_operand: position as u8,
                        role,
                    },
                )
            }
        };
        *adaptation = mode;
        arguments.push(Expression::Binding {
            id: parameter.into(),
        });
    }
    Ok((adaptations, arguments))
}

/// Represent the scoped operands inside one ordinary returning package call.
pub fn ordinary_body(
    signature: &FunctionSignature,
    requirement: &PackageCall,
    operands: &[Operand; 7],
) -> Result<AstEnvelope> {
    let prototype = dependent_call::scoped_abi_prototype(signature)?
        .ok_or_else(|| invalid("missing ordinary scoped ABI prototype"))?;
    let (abi_operands, arguments) = lower(operands)?;
    if decode_operands::<u8>(&prototype.parameters, &abi_operands, &arguments)? != *operands {
        return Err(invalid(
            "scoped ABI operand widths differ from the resolved signature",
        ));
    }
    let body = ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: prototype.parameters,
        result: BodyType::Scalar(prototype.result),
        statements: vec![Statement::Return {
            value: Expression::PackageCall {
                reference: requirement.clone(),
                signature: PackageCallSignature::ScopedAbi {
                    abi_operands,
                    result: prototype.result,
                },
                arguments,
            },
        }],
    };
    let envelope = AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body,
    };
    envelope.validate()?;
    Ok(envelope)
}

/// Reconstruct the typed words from their occurrence. A valid adaptation
/// checks the original type as well as the complete seven-register vector.
pub fn decode_operands<Slot: TryFrom<u32> + Into<u32> + Copy + Eq>(
    parameters: &[BodyType],
    adaptations: &[AbiOperand; 7],
    arguments: &[Expression],
) -> Result<[Operand<Slot>; 7]> {
    let Some(Expression::Integer {
        ty: ScalarType::Usize,
        value,
    }) = arguments.first()
    else {
        return Err(invalid("scoped ABI requires a literal syscall number"));
    };
    let number = value
        .parse::<u16>()
        .map_err(|_| invalid("invalid scoped syscall number"))?;
    let (_, _, required) = declaration(number)?;
    let bindings = arguments
        .iter()
        .skip(1)
        .take(required.len())
        .map(|expr| match expr {
            Expression::Binding { id } => Ok(*id),
            _ => Err(invalid("scoped ABI requires direct parameter bindings")),
        })
        .collect::<Result<Vec<_>>>()?;
    let words = bind(number, parameters, &bindings)?;
    let (expected, projection) = lower(&words)?;
    if *adaptations != expected || arguments != projection {
        return Err(invalid(
            "scoped ABI comparison differs from the exact operands or padding",
        ));
    }
    Ok(words)
}

/// Named wrappers bind every declared parameter once, in source order.
pub fn project_operands(tail: &SyscallTail, signature: &FunctionSignature) -> Result<[Operand; 7]> {
    let prototype = dependent_call::scoped_abi_prototype(signature)?
        .ok_or_else(|| invalid("missing ordinary scoped ABI prototype"))?;
    let parameters = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing scoped ABI parameters"))?;
    if tail.fallback.is_some()
        || prototype.result != ScalarType::I64
        || parameters.len() != tail.args.len()
        || !parameters
            .iter()
            .zip(&tail.args)
            .all(|(param, arg)| param["name"] == arg.to_string())
    {
        return Err(invalid(
            "scoped syscall requires its exact ordered signature and operands",
        ));
    }
    ordered_operands(tail.number, &prototype.parameters)
}
