//! Function ABI Contract computation from the target ABI profile
//! (ADR-073 plan items 051–052).
//!
//! ADR-073 moves the concrete ABI out of IMPORTS and into the callable
//! declaration: "Compute the concrete Function ABI Contract during build
//! from the full target profile, calling convention, exact signature and
//! target-selected layouts. Account for argument/result passing, alignment,
//! data model, variadic rules where supported, and ABI attributes; do not
//! treat OS and architecture alone as a sufficient ABI specification." This
//! module is the pure admission model for that computation, beside the
//! candidate model of plan items 048–050 (`native_candidates.rs`): the
//! caller supplies the target ABI profile identifier, the calling
//! convention, the typed signature kinds, the selected exact layouts and
//! the foreign ABI attributes, and the model derives the argument and
//! result passing rules. No host information is consulted — the
//! computation is a pure function of its inputs, so a cross-build computes
//! the requested target ABI and never the host ABI, and the same signature
//! on two targets produces two different contracts.
//!
//! Win64 accepts fixed I32, U32, I64 and U64 arguments and results,
//! plus Unit results, only on the Linux x86_64 GNU ELF profile.
//! The C type surface follows the registry functions of
//! `c_abi.rs`: `c_scalar_type` for scalars, `c_pointer_type` and
//! `c_function_type` for indirect types, borrowed scalar slices for
//! parameters, and aggregates classified through their selected exact
//! layouts. The historical per-target admission differences of
//! `CImport::check_signature` (no floats on Linux, no aggregates on
//! macOS) describe the current import lowering surface, not the target
//! ABI; the C contract classifies every registry type on every registered
//! target and leaves lowering support to plan item 053. What stays
//! registry-strict: foreign ABI attributes (`CImportCallAbi`) and the raw
//! `AbiResult` are macOS-aarch64-only, and the ADR-043 small float formats
//! and the ADR-047 x87 `F80` have no C ABI representation on any target,
//! so a signature carrying them fails closed. Plan item 052 computes the
//! same contract for `CFunction<…>` function pointers and rejects
//! ABI-incompatible callbacks at the native boundary.
//!
//! Boundary: the model is the admission computation for authoring and
//! verification. Production lowering, the linker wiring and the build
//! receipts stay with plan items 053 and 054; the historical native.rs
//! build path is unchanged.

use crate::c_abi::{
    c_function_type, c_import_slice, c_pointer_type, c_scalar_type, CImportCallAbi, RecordLayout,
    LINUX_X86_64_C_ABI, MACOS_AARCH64_C_ABI,
};
use crate::invalid;
use crate::structure::{CopyPolicy, Declaration, MemberType};
use crate::structure_layout::{
    admit_unified_structure_rows, check_layout_closure, ByteOrder, ExactLayout, TargetAbiProfile,
};
use crate::Result;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// The default C convention of the requested target (ADR-073).
pub const C_CALLING_CONVENTION: &str = "C";

/// Fixed integer calls using the Microsoft x64 convention in Linux ELF.
/// The target profile still supplies the Linux LP64 data model.
pub const WIN64_CALLING_CONVENTION: &str = "Win64";

/// Pair the canonical declaration spelling with its Rust extern spelling.
fn registered_convention(
    profile: &TargetProfile,
    name: &str,
) -> Result<(&'static str, &'static str)> {
    match name {
        C_CALLING_CONVENTION => Ok((C_CALLING_CONVENTION, "C")),
        WIN64_CALLING_CONVENTION if profile.abi == LINUX_X86_64_C_ABI => {
            Ok((WIN64_CALLING_CONVENTION, "win64"))
        }
        _ => Err(invalid(format!(
            "unsupported foreign calling convention {name} on {}",
            profile.abi
        ))),
    }
}

/// Check the edition and ABI before a signature or provider is available.
pub(crate) fn declared_convention(
    target_abi: &str,
    name: &str,
    language_version: &str,
) -> Result<(TargetProfile, &'static str)> {
    let profile = target_profile(target_abi)?;
    let (convention, _) = registered_convention(&profile, name)?;
    if convention == WIN64_CALLING_CONVENTION
        && language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Err(invalid("Win64 requires the callable-effects edition"));
    }
    Ok((profile, convention))
}

/// Select the native spelling from the classified target and convention.
pub fn rust_calling_convention(target_abi: &str, calling_convention: &str) -> Result<&'static str> {
    Ok(registered_convention(&target_profile(target_abi)?, calling_convention)?.1)
}

/// Formula revisions are scoped to the target ABI. Version 1 remains the
/// active Linux formula and the recorded historical Darwin formula.
pub const FORMULA_VERSION: u64 = 1;
const DARWIN_FORMULA_VERSION: u64 = 2;

/// A registered target ABI profile. The set follows the historical C
/// import ABI registry (`import_target`); both registered profiles are
/// LP64.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TargetProfile {
    /// Canonical ABI identifier.
    pub abi: &'static str,
    /// Formula version of the target's classification rules.
    pub formula_version: u64,
    /// Pointer-width data model of the target.
    pub data_model: &'static str,
    /// Registered architecture of the target (ADR-036).
    pub arch: &'static str,
    /// Registered OS of the target (ADR-036).
    pub os: &'static str,
}

/// Resolve the registered target ABI profile of one canonical ABI
/// identifier. The profile is selected purely by the requested target: an
/// unregistered identifier fails closed and no host detection exists.
pub fn target_profile(abi: &str) -> Result<TargetProfile> {
    let (abi, formula_version) = match abi {
        LINUX_X86_64_C_ABI => (LINUX_X86_64_C_ABI, FORMULA_VERSION),
        MACOS_AARCH64_C_ABI => (MACOS_AARCH64_C_ABI, DARWIN_FORMULA_VERSION),
        other => return Err(invalid(format!("unsupported target ABI profile {other}"))),
    };
    let (arch, os) = crate::c_abi::import_target(abi)?;
    Ok(TargetProfile { abi, formula_version, data_model: "LP64", arch, os })
}

/// Target classification of one value crossing the boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueClass {
    /// Integer-class values pass in the target's integer registers.
    Integer,
    /// Floating-class values pass in the target's floating registers.
    Floating,
    /// An aggregate classified with both integer and floating registers:
    /// System V INTEGER and SSE eightbytes in one value.
    Mixed,
    /// Memory-class values never pass in registers on this target.
    Memory,
}

/// Where the target places one value.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    /// The ordered target registers holding the value, in the order the
    /// target fills them (System V eightbyte order, AAPCS64 member order).
    Registers(Vec<String>),
    /// The value is copied to the argument stack area: register
    /// exhaustion, or a System V MEMORY-class aggregate argument.
    Stack,
    /// A Darwin anonymous argument or Win64 spill occupies an eight-byte slot.
    /// The offset is relative to the start of the outgoing argument area.
    StackSlot { byte_offset: u64, byte_size: u64 },
    /// The caller passes the value's location through a pointer in the
    /// named register: a by-reference aggregate argument, the System V
    /// hidden return pointer or the AAPCS64 indirect result register x8.
    Indirect(String),
}

/// One classified argument or result of the contract.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct AbiValue {
    /// Size of the value in bytes under the target data model.
    pub byte_size: u64,
    /// Alignment of the value in bytes.
    pub byte_alignment: u64,
    /// Target classification.
    pub class: ValueClass,
    /// Target placement.
    pub placement: Placement,
    /// The selected layout the aggregate is classified through.
    pub layout: Option<SelectedLayout>,
}

/// One classified member of a selected layout.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SelectedMember {
    /// Member name as declared.
    pub name: String,
    /// Scalar member class and registry size, or a nested aggregate.
    pub kind: SelectedMemberKind,
}

/// One classified member kind.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum SelectedMemberKind {
    /// A scalar member with its classification and registry size and
    /// alignment.
    Scalar {
        class: ValueClass,
        byte_size: u64,
        byte_alignment: u64,
    },
    /// A nested aggregate member classified through its own selected
    /// layout.
    Aggregate { layout: Box<SelectedLayout> },
}

/// The selected layout of one aggregate crossing the boundary: the exact
/// record geometry plus the classified members the classifier recurses
/// through. The caller derives it from the admitted exact-layout row and
/// declaration of the owning structure revision (plan item 051: the ABI is
/// computed from the target-selected layouts, never from host guesses).
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SelectedLayout {
    /// Exact geometry of the structure revision: field offsets, size,
    /// alignment and padding.
    pub geometry: RecordLayout,
    /// Classified members in `geometry.field_offsets` order.
    pub members: Vec<SelectedMember>,
    // Only selection from admitted rows supplies these pins. The resolution
    // already serializes exact layouts and the callback spelling separately.
    #[serde(skip)]
    pins: Option<(String, String)>,
}

/// Validate and assemble the selected layout of one aggregate from its
/// exact geometry and classified members. The members must cover the
/// geometry's field offsets; a missing or inconsistent layout fails closed
/// instead of guessing the ABI.
pub fn selected_layout(geometry: RecordLayout, members: Vec<SelectedMember>) -> Result<SelectedLayout> {
    if members.is_empty() {
        return Err(invalid("selected layout has no members"));
    }
    if members.len() != geometry.field_offsets.len() {
        return Err(invalid("selected layout members do not cover the geometry field offsets"));
    }
    if geometry.alignment == 0 || geometry.size == 0 {
        return Err(invalid("selected layout geometry has no size or alignment"));
    }
    let mut previous_offset = 0;
    for (index, member) in members.iter().enumerate() {
        let offset = geometry.field_offsets[index];
        if offset < previous_offset || offset >= geometry.size {
            return Err(invalid(format!("selected layout member {} lies outside the geometry", member.name)));
        }
        previous_offset = offset;
        match &member.kind {
            SelectedMemberKind::Scalar { byte_size, byte_alignment, .. } => {
                if *byte_size == 0 || *byte_size > 8 || *byte_alignment == 0 || *byte_alignment > *byte_size {
                    return Err(invalid(format!(
                        "selected layout member {} is not a registered scalar",
                        member.name
                    )));
                }
            }
            SelectedMemberKind::Aggregate { layout } => {
                if offset + layout.geometry.size > geometry.size {
                    return Err(invalid(format!(
                        "selected layout member {} exceeds the geometry size",
                        member.name
                    )));
                }
            }
        }
    }
    Ok(SelectedLayout { geometry, members, pins: None })
}

/// Layouts selected for a unified foreign declaration. The native emitter
/// needs the exact pins as well as the ABI classifier's member descriptions.
#[derive(Default)]
pub struct ForeignLayouts {
    pub exact: BTreeMap<String, ExactLayout>,
    pub classified: BTreeMap<String, SelectedLayout>,
}

impl crate::Package {
    /// Classify a foreign signature using the declaration owner's bindings,
    /// including when the caller is linking several admitted publications.
    pub fn foreign_layouts<'a>(
        &self, abi: &str, kinds: impl Iterator<Item = &'a Value>,
    ) -> Result<ForeignLayouts> {
        signature_layouts(LayoutSource::Package(self), abi, kinds)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum LayoutSource<'a> {
    Local(&'a crate::Tables),
    Package(&'a crate::Package),
}

impl<'a> LayoutSource<'a> {
    pub(crate) fn tables(self) -> &'a crate::Tables {
        match self {
            Self::Local(tables) => tables,
            Self::Package(package) => &package.tables,
        }
    }
}

/// Admit the structure rows and select layouts for a foreign signature
/// within one publication.
/// Scalar signatures need no structure tables. Each record requires
/// an admitted layout for the requested target ABI.
pub fn foreign_layouts<'a>(
    tables: &crate::Tables, abi: &str, kinds: impl Iterator<Item = &'a Value>,
) -> Result<ForeignLayouts> {
    signature_layouts(LayoutSource::Local(tables), abi, kinds)
}

fn signature_layouts<'a>(
    source: LayoutSource<'_>, abi: &str, kinds: impl Iterator<Item = &'a Value>,
) -> Result<ForeignLayouts> {
    let mut records = kinds.flat_map(|kind| kind.get("struct_impl_hash").and_then(Value::as_str)
        .map(|pin| (pin, None)).into_iter().chain(crate::callback_records(kind)
            .map(|(pin, layout)| (pin, Some(layout))))).peekable();
    if records.peek().is_none() {
        return Ok(ForeignLayouts::default());
    }
    // Match graph admission. Unselected unified declarations may contain
    // fields that the C classifier must reject only if it reaches them.
    let layouts = admit_unified_structure_rows(source.tables())?;
    let records: Vec<_> = records.collect();
    let selected = admitted_foreign_layouts(source, &layouts, abi, records.iter().map(|r| r.0))?;
    for (pin, expected) in records {
        if expected.is_some_and(|hash| selected.exact[pin].layout_hash() != hash) {
            return Err(invalid("callback layout differs from target selection"));
        }
    }
    Ok(selected)
}

/// Resolve only records crossing this boundary. A selected structure
/// binding disambiguates multiple stored layouts of the same declaration.
/// Inline records follow the enclosing layout's exact member pins.
pub(crate) fn admitted_foreign_layouts<'a>(
    source: LayoutSource<'_>, layouts: &BTreeMap<String, ExactLayout>, abi: &str,
    records: impl Iterator<Item = &'a str>,
) -> Result<ForeignLayouts> {
    let tables = source.tables();
    let declaration_for = |pin: &str| -> Result<Declaration> {
        let row = tables["structures"].get(pin)
            .ok_or_else(|| invalid(format!("missing structure pin {pin}")))?;
        Ok(serde_json::from_value(row["canonical_declaration"].clone())?)
    };
    let mut selected = ForeignLayouts::default();
    let profile = TargetAbiProfile { abi: abi.into(), version: 1 };
    let mut roots = Vec::new();
    for pin in records {
        let declaration = declaration_for(pin)?;
        let layout = match source {
            LayoutSource::Local(tables) => crate::structure_layout::select_declaration_layout(tables, layouts, pin, &profile),
            LayoutSource::Package(package) => package.select_declaration_layout(layouts, pin, &profile),
        }?;
        roots.push((layout.layout_hash(), declaration.name));
    }
    check_layout_closure(roots.clone(), |hash| layouts.get(hash))?;

    // Classify nested records before their containers. Admission has
    // already proved that the exact declaration and layout graphs close.
    let mut pending: Vec<_> = roots.into_iter().map(|(hash, _)| (hash, false)).collect();
    while let Some((hash, expanded)) = pending.pop() {
        let layout = &layouts[hash];
        let pin = layout.declaration_hash();
        if selected.classified.contains_key(pin) {
            continue;
        }
        let declaration = declaration_for(pin)?;
        if declaration.copy_policy != CopyPolicy::Copyable || declaration.resource.is_some() || declaration.cleanup.is_some() {
            return Err(invalid(format!("C record {} requires copy policy copyable", declaration.name)));
        }
        if !expanded {
            pending.push((hash, true));
            for name in declaration.parents.iter().map(|parent| &parent.name)
                .chain(declaration.fields.iter().map(|field| &field.name))
            {
                if let Some(nested) = layout.nested_layout_hash(name) {
                    pending.push((nested, false));
                }
            }
            continue;
        }
        let mut members = Vec::new();
        let aggregate = |pin: &str| SelectedMemberKind::Aggregate {
            layout: Box::new(selected.classified[pin].clone()),
        };
        for parent in declaration.parents {
            members.push(SelectedMember { name: parent.name, kind: aggregate(&parent.struct_impl_hash) });
        }
        for field in declaration.fields {
            if layout.field_byte_order(&field.name) != ByteOrder::Host {
                return Err(invalid("unified C import lowering requires native byte order"));
            }
            let kind = match field.kind {
                MemberType::Structure { struct_impl_hash } => aggregate(&struct_impl_hash),
                MemberType::Scalar(name) => {
                    let (_, byte_size, byte_alignment) = c_scalar_type(&name)
                        .ok_or_else(|| invalid(format!("unsupported C member {name}")))?;
                    let class = if matches!(name.as_str(), "F32" | "F64") {
                        ValueClass::Floating
                    } else {
                        ValueClass::Integer
                    };
                    SelectedMemberKind::Scalar { class, byte_size, byte_alignment }
                }
                MemberType::Constant { .. } => return Err(invalid("unsupported C enum field")),
                MemberType::FixedArray { .. } => return Err(invalid("fixed array fields are unsupported at C call boundaries")),
            };
            members.push(SelectedMember { name: field.name, kind });
        }
        let mut classified = selected_layout(layout.geometry().clone(), members)?;
        classified.pins = Some((pin.into(), layout.layout_hash().into()));
        selected.classified.insert(pin.into(), classified);
        selected.exact.insert(pin.into(), layout.clone());
    }
    Ok(selected)
}

/// A function pointer occupies one word at the enclosing call site, but its
/// own call uses a fresh register and stack allocation. Retain both the
/// exact type (including pointer mutability) and its independently classified ABI.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CallbackAbi {
    pub slot: CallbackSlot,
    pub spelling: String,
    pub contract: FunctionAbiContract,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Ord, PartialOrd)]
#[serde(rename_all = "snake_case")]
pub enum CallbackSlot {
    Parameter(usize),
    Result,
}

/// The Function ABI Contract of one callable crossing the native boundary:
/// how the target passes every argument and the result (ADR-073). The
/// contract is computed from the target profile, the calling convention,
/// the signature kinds, the selected layouts and the foreign ABI
/// attributes; the host ABI never participates. Two contracts are equal
/// exactly when the callable surfaces pass arguments and results
/// identically on the same target under the same convention (plan item
/// 052).
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct FunctionAbiContract {
    /// Canonical ABI identifier of the computing target.
    pub target_abi: &'static str,
    /// Registered architecture and OS of the computing target.
    pub arch: &'static str,
    pub os: &'static str,
    /// The calling convention of this callable, independently of its provider.
    pub calling_convention: &'static str,
    /// Formula version of the target's classification rules.
    pub formula_version: u64,
    /// Pointer-width data model of the target.
    pub data_model: &'static str,
    /// Foreign ABI attributes the contract was computed with.
    pub attributes: CImportCallAbi,
    /// Argument passing rules in signature order.
    pub parameters: Vec<AbiValue>,
    /// Result passing rule; `None` is the void (Unit) result.
    pub result: Option<AbiValue>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub callbacks: Vec<CallbackAbi>,
}

/// Compute the Function ABI Contract of one signature on one target
/// (plan item 051). `parameters` carries the ordered typed signature
/// parameter kinds (`typed["parameters"][i]["type"]`) and `result` the
/// result kind, exactly the kind surface `CImport::check_signature`
/// consumes. `layouts` maps the exact structure revisions the kinds
/// reference to their selected layouts; `attributes` carries the validated
/// foreign ABI attributes of the foreign contract.
///
/// Reject unregistered target and convention pairs, unsupported types,
/// missing selected layouts and attributes outside their registered target.
pub fn function_abi_contract(
    target_abi: &str,
    calling_convention: &str,
    language_version: &str,
    parameters: &[Value],
    result: &Value,
    layouts: &BTreeMap<String, SelectedLayout>,
    attributes: &CImportCallAbi,
) -> Result<FunctionAbiContract> {
    let (profile, calling_convention) =
        declared_convention(target_abi, calling_convention, language_version)?;
    validate_attributes(profile.abi, attributes, parameters, language_version)?;
    let contract = |parameters, result, callbacks| FunctionAbiContract {
        callbacks,
        target_abi: profile.abi,
        arch: profile.arch,
        os: profile.os,
        calling_convention,
        formula_version: profile.formula_version,
        data_model: profile.data_model,
        attributes: attributes.clone(),
        parameters,
        result,
    };
    if calling_convention == WIN64_CALLING_CONVENTION {
        let (arguments, returned) = win64_call(parameters, result)?;
        return Ok(contract(arguments, returned, Vec::new()));
    }

    // The result classifies first: the System V memory-class result
    // reserves the hidden pointer register rdi ahead of the arguments,
    // while the AAPCS64 indirect result register x8 never carries
    // arguments.
    let mut pools = Pools::default();
    let parsed_result = parse_kind(profile.abi, language_version, result, false)?;
    let result_value = match profile.abi {
        LINUX_X86_64_C_ABI => sysv_result(parsed_result.as_ref(), &mut pools, layouts)?,
        _ => darwin_result(parsed_result.as_ref(), layouts)?,
    };

    let variadic_after = attributes.variadic_after.filter(|&after| after < parameters.len());
    let mut stack_bytes = 0;
    let mut parameter_values = Vec::new();
    for (index, kind) in parameters.iter().enumerate() {
        let parsed = parse_kind(profile.abi, language_version, kind, true)?;
        let pointer_only = attributes.pointer_only.contains(&index);
        let value = match profile.abi {
            LINUX_X86_64_C_ABI => {
                sysv_argument(parsed.as_ref(), pointer_only, &mut pools, layouts)?
            }
            _ if variadic_after.is_some_and(|after| index >= after) => {
                darwin_variadic_argument(parsed.as_ref(), &mut stack_bytes)?
            }
            _ => {
                let value = darwin_argument(parsed.as_ref(), pointer_only, &mut pools, layouts)?;
                if variadic_after.is_some() && value.placement == Placement::Stack {
                    // A large indirect aggregate spills its pointer. Other
                    // named values occupy their naturally packed stack space.
                    let (size, alignment) = if value.class == ValueClass::Memory {
                        (8, 8)
                    } else {
                        (value.byte_size, value.byte_alignment)
                    };
                    reserve_stack(&mut stack_bytes, size, alignment)?;
                }
                value
            }
        };
        parameter_values.push(value);
    }

    // CFunction operands cannot themselves be function pointers, so recursion
    // stops at one level. The enclosing call's attributes do not propagate.
    let mut callbacks = Vec::new();
    for (slot, kind) in parameters.iter().enumerate()
        .map(|(index, kind)| (CallbackSlot::Parameter(index), kind))
        .chain([(CallbackSlot::Result, result)])
    {
        if let Some(spelling) = kind.as_str().filter(|s| c_function_type(language_version, s).is_some()) {
            callbacks.push(CallbackAbi {
                slot,
                spelling: spelling.to_owned(),
                contract: function_pointer_contract_with_layouts(profile.abi, calling_convention, language_version, spelling, layouts)?,
            });
        }
    }
    Ok(contract(parameter_values, result_value, callbacks))
}

/// The caller reserves four home slots even when fewer registers are used.
/// Stack offsets are relative to the outgoing area before the return address.
fn win64_call(parameters: &[Value], result: &Value) -> Result<(Vec<AbiValue>, Option<AbiValue>)> {
    fn integer(kind: &Value, placement: Placement) -> Result<AbiValue> {
        let (_, byte_size, byte_alignment) = kind
            .as_str()
            .filter(|name| matches!(*name, "I32" | "U32" | "I64" | "U64"))
            .and_then(c_scalar_type)
            .ok_or_else(|| invalid(format!("unsupported Win64 integer type {kind}")))?;
        Ok(AbiValue {
            byte_size,
            byte_alignment,
            class: ValueClass::Integer,
            placement,
            layout: None,
        })
    }
    let registers = ["rcx", "rdx", "r8", "r9"];
    let mut arguments = Vec::with_capacity(parameters.len());
    for (index, kind) in parameters.iter().enumerate() {
        let placement = match registers.get(index) {
            Some(name) => Placement::Registers(vec![(*name).into()]),
            None => Placement::StackSlot {
                byte_offset: (index as u64) * 8,
                byte_size: 8,
            },
        };
        arguments.push(integer(kind, placement)?);
    }
    let returned = (result != "Unit")
        .then(|| integer(result, Placement::Registers(vec!["rax".into()])))
        .transpose()?;
    Ok((arguments, returned))
}

/// Validate the foreign ABI attributes against their registered target and
/// the signature, following the historical registry rules: the explicit
/// call ABI is available on macOS aarch64 only, pointer-only slots must
/// address borrowed scalar slice parameters in strictly increasing order,
/// and a variadic tail needs a fixed prefix of explicitly promoted scalar
/// or pointer types.
fn validate_attributes(
    abi: &str,
    attributes: &CImportCallAbi,
    parameters: &[Value],
    language_version: &str,
) -> Result<()> {
    if attributes.pointer_only.is_empty() && attributes.variadic_after.is_none() {
        return Ok(());
    }
    if abi != MACOS_AARCH64_C_ABI {
        return Err(invalid("explicit C call ABI is available on macOS aarch64"));
    }
    if attributes.pointer_only.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(invalid("pointer_only indices must be strictly increasing"));
    }
    for &index in &attributes.pointer_only {
        let slice = parameters.get(index).map(c_import_slice).unwrap_or(None);
        if slice.is_none() {
            return Err(invalid("pointer_only requires borrowed scalar slice parameters"));
        }
    }
    if let Some(after) = attributes.variadic_after {
        if after == 0 || after > parameters.len() {
            return Err(invalid(
                "C variadic arguments require a fixed prefix and explicitly promoted scalar or pointer types",
            ));
        }
        for kind in &parameters[after..] {
            let name = kind.as_str().unwrap_or_default();
            if !matches!(name, "I32" | "U32" | "I64" | "U64" | "F64")
                && c_pointer_type(language_version, name).is_none()
            {
                return Err(invalid(
                    "C variadic arguments require a fixed prefix and explicitly promoted scalar or pointer types",
                ));
            }
        }
    }
    Ok(())
}

/// One parsed signature kind: the registry view of a typed signature type.
#[derive(Clone, Debug, Eq, PartialEq)]
enum ParsedKind {
    /// A registered scalar with its size, alignment and classification.
    Scalar { byte_size: u64, byte_alignment: u64, class: ValueClass },
    /// A nullable C data pointer or a C function pointer: one integer word.
    Pointer,
    /// A borrowed scalar slice parameter: a pointer, plus a length unless
    /// the foreign contract pins the slot pointer-only.
    Slice { with_length: bool },
    /// An aggregate classified through its selected exact layout.
    Record { struct_impl_hash: String },
}

/// Parse one typed signature kind against the registry. The type surface
/// is the registry of `c_abi.rs`: scalars from `c_scalar_type`, indirect
/// types from `c_pointer_type` and `c_function_type`, borrowed scalar
/// slices for parameters, and aggregates by exact structure revision.
/// Anything else — including the ADR-047 x87 `F80`, the ADR-043 small
/// float formats and SIMD types — has no C ABI representation and fails.
/// A `Unit` result parses to `None` (void); a `Unit` parameter and a
/// borrowed slice result are not representable. The raw `AbiResult` is the
/// macOS aarch64 raw result.
fn parse_kind(
    abi: &str,
    language_version: &str,
    kind: &Value,
    is_parameter: bool,
) -> Result<Option<ParsedKind>> {
    let unsupported = || invalid(format!("type {kind} has no supported C ABI representation"));
    if let Some(name) = kind.as_str() {
        if let Some((_, byte_size, byte_alignment)) = c_scalar_type(name) {
            let class = if name == "F32" || name == "F64" {
                ValueClass::Floating
            } else {
                ValueClass::Integer
            };
            return Ok(Some(ParsedKind::Scalar { byte_size, byte_alignment, class }));
        }
        if name == "Unit" {
            return if is_parameter {
                Err(unsupported())
            } else {
                Ok(None)
            };
        }
        if name == "AbiResult" {
            if is_parameter || abi != MACOS_AARCH64_C_ABI {
                return Err(invalid("the raw AbiResult is a macOS aarch64 C result"));
            }
            return Ok(Some(ParsedKind::Scalar { byte_size: 8, byte_alignment: 8, class: ValueClass::Integer }));
        }
        if c_pointer_type(language_version, name).is_some()
            || c_function_type(language_version, name).is_some()
        {
            return Ok(Some(ParsedKind::Pointer));
        }
        if is_parameter && c_import_slice(kind).is_some() {
            return Ok(Some(ParsedKind::Slice { with_length: true }));
        }
        return Err(unsupported());
    }
    if is_parameter && c_import_slice(kind).is_some() {
        return Ok(Some(ParsedKind::Slice { with_length: true }));
    }
    if let Some(hash) = kind.get("struct_impl_hash").and_then(Value::as_str) {
        return Ok(Some(ParsedKind::Record { struct_impl_hash: hash.to_owned() }));
    }
    Err(unsupported())
}

/// The shared register pools while the contract classifies the parameters
/// in order.
#[derive(Clone, Copy, Default)]
struct Pools {
    integer: usize,
    floating: usize,
}

/// Absolute-offset scalar leaves of a selected layout, for classification.
fn leaves(layout: &SelectedLayout, base: u64) -> Vec<(u64, u64, ValueClass)> {
    let mut out = Vec::new();
    for (index, member) in layout.members.iter().enumerate() {
        let offset = base + layout.geometry.field_offsets[index];
        match &member.kind {
            SelectedMemberKind::Scalar { class, byte_size, .. } => out.push((offset, *byte_size, *class)),
            SelectedMemberKind::Aggregate { layout } => out.extend(leaves(layout, offset)),
        }
    }
    out
}

/// A selected layout checked against the classifier's own invariants.
fn checked_layout<'a>(
    layouts: &'a BTreeMap<String, SelectedLayout>,
    struct_impl_hash: &str,
) -> Result<&'a SelectedLayout> {
    let layout = layouts
        .get(struct_impl_hash)
        .ok_or_else(|| invalid(format!("missing selected layout for structure {struct_impl_hash}")))?;
    if layout.members.is_empty() || layout.members.len() != layout.geometry.field_offsets.len() {
        return Err(invalid(format!(
            "selected layout for structure {struct_impl_hash} does not describe its geometry"
        )));
    }
    Ok(layout)
}

/// Per-eightbyte classification of a System V aggregate that fits in two
/// eightbytes (step 5 of the psABI classification: INTEGER dominates
/// within one eightbyte, padding-only eightbytes classify INTEGER, and a
/// mixed INTEGER/SSE eightbyte merges into INTEGER).
fn sysv_eightbytes(size: u64, fields: &[(u64, u64, ValueClass)]) -> Vec<ValueClass> {
    (0..size.div_ceil(8))
        .map(|eightbyte| {
            let start = eightbyte * 8;
            let end = (start + 8).min(size);
            let mut class: Option<ValueClass> = None;
            for &(field_start, field_size, field_class) in fields {
                if field_start < end && field_start + field_size > start {
                    class = Some(match class {
                        None => field_class,
                        Some(previous) if previous == field_class => previous,
                        // INTEGER dominates within one eightbyte; MEMORY
                        // members cannot occur in a register-classified
                        // aggregate, because the aggregate itself would
                        // exceed two eightbytes.
                        Some(_) => ValueClass::Integer,
                    });
                }
            }
            class.unwrap_or(ValueClass::Integer)
        })
        .collect()
}

/// The classification of a whole System V value from its eightbytes.
fn sysv_class(classes: &[ValueClass]) -> ValueClass {
    let integer = classes.iter().any(|class| matches!(class, ValueClass::Integer | ValueClass::Mixed));
    let floating = classes.iter().any(|class| matches!(class, ValueClass::Floating | ValueClass::Mixed));
    match (integer, floating) {
        (true, true) => ValueClass::Mixed,
        (true, false) => ValueClass::Integer,
        (false, true) => ValueClass::Floating,
        (false, false) => ValueClass::Memory,
    }
}

/// System V register constants: six integer argument registers, eight SSE
/// registers, and the return registers rax, rdx, xmm0, xmm1.
const SYSV_INTEGER_REGISTERS: usize = 6;
const SYSV_SSE_REGISTERS: usize = 8;
const SYSV_INTEGER_ARGUMENT_REGISTERS: [&str; SYSV_INTEGER_REGISTERS] =
    ["rdi", "rsi", "rdx", "rcx", "r8", "r9"];
const SYSV_INTEGER_RETURN_REGISTERS: [&str; 2] = ["rax", "rdx"];

/// Register an aggregate's eightbytes against the argument pools; the
/// whole aggregate goes to the stack when either class runs out.
fn sysv_registers(pools: &mut Pools, classes: &[ValueClass]) -> Option<Vec<String>> {
    let integer = classes.iter().filter(|class| **class == ValueClass::Integer).count();
    let floating = classes.iter().filter(|class| **class == ValueClass::Floating).count();
    if pools.integer + integer > SYSV_INTEGER_REGISTERS
        || pools.floating + floating > SYSV_SSE_REGISTERS
    {
        return None;
    }
    let mut names = Vec::new();
    for class in classes {
        match class {
            ValueClass::Integer => {
                names.push(SYSV_INTEGER_ARGUMENT_REGISTERS[pools.integer].into());
                pools.integer += 1;
            }
            ValueClass::Floating => {
                names.push(format!("xmm{}", pools.floating));
                pools.floating += 1;
            }
            ValueClass::Mixed | ValueClass::Memory => return None,
        }
    }
    Some(names)
}

/// Classify one System V argument. Scalars pass one integer or SSE
/// register; aggregates classify per eightbyte and go to the stack when
/// they exceed two eightbytes or exhaust either register class.
fn sysv_argument(
    parsed: Option<&ParsedKind>,
    pointer_only: bool,
    pools: &mut Pools,
    layouts: &BTreeMap<String, SelectedLayout>,
) -> Result<AbiValue> {
    let parsed = parsed.expect("a C ABI parameter is never void");
    let integer_words = |pools: &mut Pools, words: usize| {
        let placement = if pools.integer + words <= SYSV_INTEGER_REGISTERS {
            let mut names = Vec::new();
            for _ in 0..words {
                names.push(SYSV_INTEGER_ARGUMENT_REGISTERS[pools.integer].into());
                pools.integer += 1;
            }
            Placement::Registers(names)
        } else {
            Placement::Stack
        };
        AbiValue {
            byte_size: words as u64 * 8,
            byte_alignment: 8,
            class: ValueClass::Integer,
            placement,
            layout: None,
        }
    };
    Ok(match parsed {
        ParsedKind::Scalar { byte_size, byte_alignment, class: ValueClass::Floating } => {
            let placement = if pools.floating < SYSV_SSE_REGISTERS {
                let register = format!("xmm{}", pools.floating);
                pools.floating += 1;
                Placement::Registers(vec![register])
            } else {
                Placement::Stack
            };
            AbiValue {
                byte_size: *byte_size,
                byte_alignment: *byte_alignment,
                class: ValueClass::Floating,
                placement,
                layout: None,
            }
        }
        ParsedKind::Scalar { byte_size, byte_alignment, class: ValueClass::Integer } => {
            let mut value = integer_words(pools, 1);
            value.byte_size = *byte_size;
            value.byte_alignment = *byte_alignment;
            value
        }
        ParsedKind::Scalar { class: ValueClass::Mixed | ValueClass::Memory, .. } => {
            return Err(invalid("a scalar never classifies as an aggregate"))
        }
        ParsedKind::Pointer => integer_words(pools, 1),
        ParsedKind::Slice { with_length } => integer_words(pools, if *with_length && !pointer_only { 2 } else { 1 }),
        ParsedKind::Record { struct_impl_hash } => {
            let layout = checked_layout(layouts, struct_impl_hash)?.clone();
            let size = layout.geometry.size;
            let alignment = layout.geometry.alignment;
            if size > 16 {
                return Ok(AbiValue {
                    byte_size: size,
                    byte_alignment: alignment,
                    class: ValueClass::Memory,
                    placement: Placement::Stack,
                    layout: Some(layout),
                });
            }
            let classes = sysv_eightbytes(size, &leaves(&layout, 0));
            match sysv_registers(pools, &classes) {
                Some(registers) => AbiValue {
                    byte_size: size,
                    byte_alignment: alignment,
                    class: sysv_class(&classes),
                    placement: Placement::Registers(registers),
                    layout: Some(layout),
                },
                None => AbiValue {
                    byte_size: size,
                    byte_alignment: alignment,
                    class: ValueClass::Memory,
                    placement: Placement::Stack,
                    layout: Some(layout),
                },
            }
        }
    })
}

/// Classify one System V result. Scalars return in rax or xmm0; aggregates
/// of up to two eightbytes return in rax, rdx, xmm0, xmm1 by position; a
/// larger aggregate returns through the hidden pointer in rdi, which
/// reserves the first integer argument slot.
fn sysv_result(
    parsed: Option<&ParsedKind>,
    pools: &mut Pools,
    layouts: &BTreeMap<String, SelectedLayout>,
) -> Result<Option<AbiValue>> {
    let Some(parsed) = parsed else { return Ok(None) };
    Ok(Some(match parsed {
        ParsedKind::Scalar { byte_size, byte_alignment, class: ValueClass::Floating } => AbiValue {
            byte_size: *byte_size,
            byte_alignment: *byte_alignment,
            class: ValueClass::Floating,
            placement: Placement::Registers(vec!["xmm0".into()]),
            layout: None,
        },
        ParsedKind::Scalar { byte_size, byte_alignment, class: ValueClass::Integer } => AbiValue {
            byte_size: *byte_size,
            byte_alignment: *byte_alignment,
            class: ValueClass::Integer,
            placement: Placement::Registers(vec!["rax".into()]),
            layout: None,
        },
        ParsedKind::Scalar { class: ValueClass::Mixed | ValueClass::Memory, .. } => {
            return Err(invalid("a scalar never classifies as an aggregate"))
        }
        ParsedKind::Pointer => AbiValue {
            byte_size: 8,
            byte_alignment: 8,
            class: ValueClass::Integer,
            placement: Placement::Registers(vec!["rax".into()]),
            layout: None,
        },
        ParsedKind::Slice { .. } => return Err(invalid("a borrowed slice has no C ABI result representation")),
        ParsedKind::Record { struct_impl_hash } => {
            let layout = checked_layout(layouts, struct_impl_hash)?.clone();
            let size = layout.geometry.size;
            let alignment = layout.geometry.alignment;
            if size > 16 {
                pools.integer = 1;
                return Ok(Some(AbiValue {
                    byte_size: size,
                    byte_alignment: alignment,
                    class: ValueClass::Memory,
                    placement: Placement::Indirect("rdi".into()),
                    layout: Some(layout),
                }));
            }
            let classes = sysv_eightbytes(size, &leaves(&layout, 0));
            let mut registers = Vec::new();
            let mut integer_index = 0;
            let mut floating_index = 0;
            for class in &classes {
                match class {
                    ValueClass::Integer => {
                        registers.push(SYSV_INTEGER_RETURN_REGISTERS[integer_index].into());
                        integer_index += 1;
                    }
                    ValueClass::Floating => {
                        registers.push(format!("xmm{floating_index}"));
                        floating_index += 1;
                    }
                    ValueClass::Mixed | ValueClass::Memory => {
                        return Err(invalid("an eightbyte never classifies as an aggregate"))
                    }
                }
            }
            AbiValue {
                byte_size: size,
                byte_alignment: alignment,
                class: sysv_class(&classes),
                placement: Placement::Registers(registers),
                layout: Some(layout),
            }
        }
    }))
}

/// AAPCS64-like register constants: eight integer registers, eight
/// floating registers, and the indirect result register x8.
const DARWIN_INTEGER_REGISTERS: usize = 8;
const DARWIN_FLOATING_REGISTERS: usize = 8;
const DARWIN_INDIRECT_RESULT_REGISTER: &str = "x8";

/// Classify one AAPCS64-like argument. Scalars pass one integer or
/// floating register; homogeneous floating aggregates of up to four
/// members pass in consecutive floating registers; other composites of at
/// most sixteen bytes pass in integer registers and larger composites pass
/// by reference. Named parameters of variadic declarations follow the
/// same rules as ordinary parameters.
fn darwin_argument(
    parsed: Option<&ParsedKind>,
    pointer_only: bool,
    pools: &mut Pools,
    layouts: &BTreeMap<String, SelectedLayout>,
) -> Result<AbiValue> {
    let parsed = parsed.expect("a C ABI parameter is never void");
    let integer_words = |pools: &mut Pools, words: usize| {
        let placement = if pools.integer + words <= DARWIN_INTEGER_REGISTERS {
            let mut names = Vec::new();
            for _ in 0..words {
                names.push(format!("x{}", pools.integer));
                pools.integer += 1;
            }
            Placement::Registers(names)
        } else {
            Placement::Stack
        };
        AbiValue {
            byte_size: words as u64 * 8,
            byte_alignment: 8,
            class: ValueClass::Integer,
            placement,
            layout: None,
        }
    };
    let floating_register = |pools: &mut Pools, byte_size: u64| -> Option<String> {
        if pools.floating < DARWIN_FLOATING_REGISTERS {
            let register = if byte_size == 4 {
                format!("s{}", pools.floating)
            } else {
                format!("d{}", pools.floating)
            };
            pools.floating += 1;
            Some(register)
        } else {
            None
        }
    };
    Ok(match parsed {
        ParsedKind::Scalar { byte_size, byte_alignment, class: ValueClass::Floating } => {
            let placement = match floating_register(pools, *byte_size) {
                Some(register) => Placement::Registers(vec![register]),
                None => Placement::Stack,
            };
            AbiValue {
                byte_size: *byte_size,
                byte_alignment: *byte_alignment,
                class: ValueClass::Floating,
                placement,
                layout: None,
            }
        }
        ParsedKind::Scalar { byte_size, byte_alignment, class: ValueClass::Integer } => {
            let mut value = integer_words(pools, 1);
            value.byte_size = *byte_size;
            value.byte_alignment = *byte_alignment;
            value
        }
        ParsedKind::Scalar { class: ValueClass::Mixed | ValueClass::Memory, .. } => {
            return Err(invalid("a scalar never classifies as an aggregate"))
        }
        ParsedKind::Pointer => integer_words(pools, 1),
        ParsedKind::Slice { with_length } => integer_words(pools, if *with_length && !pointer_only { 2 } else { 1 }),
        ParsedKind::Record { struct_impl_hash } => {
            let layout = checked_layout(layouts, struct_impl_hash)?.clone();
            let size = layout.geometry.size;
            let alignment = layout.geometry.alignment;
            let fields = leaves(&layout, 0);
            // Homogeneous floating aggregate: every leaf is the same float
            // type and the aggregate fills at most four floating registers.
            let homogeneous = !fields.is_empty()
                && fields.iter().all(|(_, _, class)| *class == ValueClass::Floating)
                && fields.iter().all(|(_, size, _)| *size == fields[0].1)
                && fields.len() <= 4;
            if homogeneous {
                let registers = (0..fields.len()).filter_map(|_| floating_register(pools, fields[0].1)).collect::<Vec<_>>();
                let placement = if registers.len() == fields.len() {
                    Placement::Registers(registers)
                } else {
                    Placement::Stack
                };
                return Ok(AbiValue {
                    byte_size: size,
                    byte_alignment: alignment,
                    class: ValueClass::Floating,
                    placement,
                    layout: Some(layout),
                });
            }
            if size > 16 {
                // A longer composite passes by reference: one integer
                // register carries the caller-allocated location.
                let placement = if pools.integer < DARWIN_INTEGER_REGISTERS {
                    let register = format!("x{}", pools.integer);
                    pools.integer += 1;
                    Placement::Indirect(register)
                } else {
                    Placement::Stack
                };
                return Ok(AbiValue {
                    byte_size: size,
                    byte_alignment: alignment,
                    class: ValueClass::Memory,
                    placement,
                    layout: Some(layout),
                });
            }
            let mut value = integer_words(pools, size.div_ceil(8) as usize);
            value.byte_size = size;
            value.byte_alignment = alignment;
            value.layout = Some(layout);
            value
        }
    })
}

fn reserve_stack(used: &mut u64, size: u64, alignment: u64) -> Result<u64> {
    let overflow = || invalid("Darwin argument stack size overflow");
    let offset = used.checked_next_multiple_of(alignment).ok_or_else(overflow)?;
    *used = offset.checked_add(size).ok_or_else(overflow)?;
    Ok(offset)
}

/// The foreign ABI attribute validator admits only promoted scalar and
/// pointer kinds in the anonymous tail. Apple places each in an eight-byte
/// slot, after the fixed argument spills, regardless of free registers.
fn darwin_variadic_argument(parsed: Option<&ParsedKind>, stack_bytes: &mut u64) -> Result<AbiValue> {
    let (byte_size, byte_alignment, class) = match parsed {
        Some(ParsedKind::Scalar { byte_size, byte_alignment, class }) => (*byte_size, *byte_alignment, *class),
        Some(ParsedKind::Pointer) => (8, 8, ValueClass::Integer),
        _ => return Err(invalid("unsupported Darwin anonymous argument")),
    };
    let byte_offset = reserve_stack(stack_bytes, 8, 8)?;
    Ok(AbiValue {
        byte_size, byte_alignment, class,
        placement: Placement::StackSlot { byte_offset, byte_size: 8 },
        layout: None,
    })
}

/// Classify one AAPCS64-like result. Scalars return in x0 or in s0/d0; a
/// homogeneous floating aggregate returns in consecutive floating
/// registers; other composites of at most sixteen bytes return in x0 and
/// x1, and a longer composite returns through the indirect result register
/// x8, which never carries arguments.
fn darwin_result(
    parsed: Option<&ParsedKind>,
    layouts: &BTreeMap<String, SelectedLayout>,
) -> Result<Option<AbiValue>> {
    let Some(parsed) = parsed else { return Ok(None) };
    let floating = |byte_size: u64, index: usize| {
        if byte_size == 4 {
            format!("s{index}")
        } else {
            format!("d{index}")
        }
    };
    Ok(Some(match parsed {
        ParsedKind::Scalar { byte_size, byte_alignment, class: ValueClass::Floating } => AbiValue {
            byte_size: *byte_size,
            byte_alignment: *byte_alignment,
            class: ValueClass::Floating,
            placement: Placement::Registers(vec![floating(*byte_size, 0)]),
            layout: None,
        },
        ParsedKind::Scalar { byte_size, byte_alignment, class: ValueClass::Integer } => AbiValue {
            byte_size: *byte_size,
            byte_alignment: *byte_alignment,
            class: ValueClass::Integer,
            placement: Placement::Registers(vec!["x0".into()]),
            layout: None,
        },
        ParsedKind::Scalar { class: ValueClass::Mixed | ValueClass::Memory, .. } => {
            return Err(invalid("a scalar never classifies as an aggregate"))
        }
        ParsedKind::Pointer => AbiValue {
            byte_size: 8,
            byte_alignment: 8,
            class: ValueClass::Integer,
            placement: Placement::Registers(vec!["x0".into()]),
            layout: None,
        },
        ParsedKind::Slice { .. } => return Err(invalid("a borrowed slice has no C ABI result representation")),
        ParsedKind::Record { struct_impl_hash } => {
            let layout = checked_layout(layouts, struct_impl_hash)?.clone();
            let size = layout.geometry.size;
            let alignment = layout.geometry.alignment;
            let fields = leaves(&layout, 0);
            let homogeneous = !fields.is_empty()
                && fields.iter().all(|(_, _, class)| *class == ValueClass::Floating)
                && fields.iter().all(|(_, leaf_size, _)| *leaf_size == fields[0].1)
                && fields.len() <= 4;
            if homogeneous {
                return Ok(Some(AbiValue {
                    byte_size: size,
                    byte_alignment: alignment,
                    class: ValueClass::Floating,
                    placement: Placement::Registers(
                        (0..fields.len()).map(|index| floating(fields[0].1, index)).collect(),
                    ),
                    layout: Some(layout),
                }));
            }
            if size > 16 {
                return Ok(Some(AbiValue {
                    byte_size: size,
                    byte_alignment: alignment,
                    class: ValueClass::Memory,
                    placement: Placement::Indirect(DARWIN_INDIRECT_RESULT_REGISTER.into()),
                    layout: Some(layout),
                }));
            }
            AbiValue {
                byte_size: size,
                byte_alignment: alignment,
                class: ValueClass::Integer,
                placement: Placement::Registers(
                    (0..size.div_ceil(8)).map(|index| format!("x{index}")).collect(),
                ),
                layout: Some(layout),
            }
        }
    }))
}

/// Compute the Function ABI Contract of a `CFunction<…>` function pointer
/// type (plan item 052): the callable surface a callback crosses the
/// native boundary with. This convenience form has no selected layouts.
/// Use `function_pointer_contract_with_layouts` for aggregate operands.
/// The outer call's attributes do not apply to the callback frame.
/// The declared convention must be the registered C convention: a
/// callback surface declared with another convention fails closed instead
/// of being silently treated as C (ADR-073 — function pointers and
/// callbacks crossing the native boundary must retain compatible
/// convention information).
pub fn function_pointer_contract(
    target_abi: &str,
    calling_convention: &str,
    language_version: &str,
    spelling: &str,
) -> Result<FunctionAbiContract> {
    function_pointer_contract_with_layouts(target_abi, calling_convention, language_version, spelling, &BTreeMap::new())
}

/// Classify a fresh callback frame. Only selected host-order POD layouts
/// may satisfy a pinned operand, even if another declaration has equal geometry.
pub fn function_pointer_contract_with_layouts(
    target_abi: &str, calling_convention: &str, language_version: &str, spelling: &str,
    layouts: &BTreeMap<String, SelectedLayout>,
) -> Result<FunctionAbiContract> {
    if calling_convention != C_CALLING_CONVENTION {
        return Err(invalid(format!(
            "unsupported foreign calling convention {calling_convention} for CFunction"
        )));
    }
    let Some((operands, result)) = c_function_type(language_version, spelling) else {
        return Err(invalid(format!(
            "function pointer type {spelling} has no supported C ABI representation"
        )));
    };
    let resolve = |name: &str| -> Result<Value> {
        let Some((pin, hash)) = crate::c_callback_record(name) else {
            return Ok(Value::String(name.into()));
        };
        let layout = checked_layout(layouts, pin)?;
        if target_abi != LINUX_X86_64_C_ABI || layout.geometry.size == 0
            || !layout.pins.as_ref().is_some_and(|(p, h)| p == pin && h == hash)
        {
            return Err(invalid("callback requires an exact nonempty Linux C record layout"));
        }
        Ok(serde_json::json!({"struct_impl_hash":pin}))
    };
    let parameters = operands.into_iter().map(resolve).collect::<Result<Vec<_>>>()?;
    let result_kind = resolve(result)?;
    function_abi_contract(
        target_abi,
        calling_convention,
        language_version,
        &parameters,
        &result_kind,
        layouts,
        &CImportCallAbi::default(),
    )
}

/// Reject an ABI-incompatible callback at the native boundary (plan item
/// 052). The callback crosses with the convention it declares and the
/// argument and result passing rules its own surface computes; a declared
/// convention that differs from the expected contract's convention fails
/// closed with a named diagnostic, and a computed contract that differs in
/// the target, formula version, data model, attributes, arity or any
/// argument or result rule fails with the first differing rule. Nothing is
/// coerced: ABI-equal types with different spellings stay compatible,
/// because compatibility is the computed contract, never the spelling.
pub fn require_callback_compatibility(
    expected: &FunctionAbiContract,
    declared_convention: &str,
    actual: &FunctionAbiContract,
) -> Result<()> {
    if declared_convention != expected.calling_convention {
        return Err(invalid(format!(
            "callback calling convention {declared_convention} does not match the expected convention {}",
            expected.calling_convention
        )));
    }
    if declared_convention != C_CALLING_CONVENTION {
        return Err(invalid("unsupported callback calling convention"));
    }
    if actual == expected {
        return Ok(());
    }
    if actual.target_abi != expected.target_abi {
        return Err(invalid(format!(
            "callback ABI target {} does not match the expected target {}",
            actual.target_abi, expected.target_abi
        )));
    }
    if actual.calling_convention != expected.calling_convention {
        return Err(invalid(format!(
            "callback calling convention {} does not match the expected convention {}",
            actual.calling_convention, expected.calling_convention
        )));
    }
    if actual.formula_version != expected.formula_version {
        return Err(invalid(format!(
            "callback ABI formula version {} does not match the expected formula version {}",
            actual.formula_version, expected.formula_version
        )));
    }
    if actual.data_model != expected.data_model {
        return Err(invalid(format!(
            "callback ABI data model {} does not match the expected data model {}",
            actual.data_model, expected.data_model
        )));
    }
    if actual.attributes != expected.attributes {
        return Err(invalid("callback foreign ABI attributes do not match the expected contract"));
    }
    if actual.parameters.len() != expected.parameters.len() {
        return Err(invalid(format!(
            "callback argument count {} does not match the expected argument count {}",
            actual.parameters.len(),
            expected.parameters.len()
        )));
    }
    for (index, (expected_argument, actual_argument)) in
        expected.parameters.iter().zip(&actual.parameters).enumerate()
    {
        if expected_argument != actual_argument {
            return Err(invalid(format!(
                "callback argument {index} passes as {actual_argument:?} but the boundary expects {expected_argument:?}"
            )));
        }
    }
    if actual.result != expected.result {
        return Err(invalid(format!(
            "callback result passes as {:?} but the boundary expects {:?}",
            actual.result, expected.result
        )));
    }
    Err(invalid("callback ABI contracts differ"))
}

/// The full boundary check (plan item 052): compute the actual callback
/// contract from its declared spelling on the requested target and require
/// compatibility with the expected contract. A surface that the spelling
/// grammar does not admit, a non-C declared convention and any
/// ABI-incompatible rule fail closed.
pub fn check_callback_boundary(
    expected: &FunctionAbiContract,
    target_abi: &str,
    declared_convention: &str,
    language_version: &str,
    actual_spelling: &str,
) -> Result<()> {
    let actual =
        function_pointer_contract(target_abi, declared_convention, language_version, actual_spelling)?;
    require_callback_compatibility(expected, declared_convention, &actual)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CALLABLE_EFFECTS_LANGUAGE_VERSION;
    use serde_json::json;

    const LINUX: &str = LINUX_X86_64_C_ABI;
    const MACOS: &str = MACOS_AARCH64_C_ABI;

    fn scalar_kinds(names: &[&str]) -> Vec<Value> {
        names.iter().map(|name| json!(name)).collect()
    }

    fn record_kind(hash: &str) -> Value {
        json!({"struct_impl_hash": hash})
    }

    fn member(name: &str, class: ValueClass, byte_size: u64) -> SelectedMember {
        SelectedMember {
            name: name.into(),
            kind: SelectedMemberKind::Scalar { class, byte_size, byte_alignment: byte_size },
        }
    }

    fn layout(size: u64, alignment: u64, offsets: &[u64], members: Vec<SelectedMember>) -> SelectedLayout {
        selected_layout(
            RecordLayout {
                field_offsets: offsets.to_vec(),
                size,
                alignment,
                internal_padding: vec![],
                trailing_padding: 0,
                array_stride: size,
            },
            members,
        )
        .unwrap()
    }

    fn contract(
        target: &str,
        parameters: &[Value],
        result: &Value,
        layouts: &BTreeMap<String, SelectedLayout>,
        attributes: &CImportCallAbi,
    ) -> Result<FunctionAbiContract> {
        function_abi_contract(target, C_CALLING_CONVENTION, CALLABLE_EFFECTS_LANGUAGE_VERSION, parameters, result, layouts, attributes)
    }

    fn registers(value: &AbiValue) -> &[String] {
        match &value.placement {
            Placement::Registers(names) => names,
            other => panic!("expected registers, got {other:?}"),
        }
    }

    #[test]
    fn scalar_arguments_classify_per_target() {
        let parameters = scalar_kinds(&["I64", "F64", "F32", "Bool", "U64"]);
        let result = json!("I64");
        let layouts = BTreeMap::new();
        let attributes = CImportCallAbi::default();

        let sysv = contract(LINUX, &parameters, &result, &layouts, &attributes).unwrap();
        assert_eq!((sysv.arch, sysv.os, sysv.target_abi, sysv.data_model), ("x86_64", "linux", LINUX, "LP64"));
        assert_eq!(sysv.formula_version, FORMULA_VERSION);
        assert_eq!(sysv.calling_convention, C_CALLING_CONVENTION);
        assert_eq!(registers(&sysv.parameters[0]), ["rdi"]);
        assert_eq!(registers(&sysv.parameters[1]), ["xmm0"]);
        assert_eq!(sysv.parameters[1].class, ValueClass::Floating);
        assert_eq!(registers(&sysv.parameters[2]), ["xmm1"]);
        assert_eq!(registers(&sysv.parameters[3]), ["rsi"]);
        assert_eq!(sysv.parameters[3].byte_size, 1);
        assert_eq!(registers(&sysv.parameters[4]), ["rdx"]);
        assert_eq!(registers(sysv.result.as_ref().unwrap()), ["rax"]);

        let darwin = contract(MACOS, &parameters, &result, &layouts, &attributes).unwrap();
        assert_eq!((darwin.arch, darwin.os, darwin.target_abi, darwin.data_model), ("aarch64", "macos", MACOS, "LP64"));
        assert_eq!(registers(&darwin.parameters[0]), ["x0"]);
        // The F32 and F64 floating registers share one AAPCS64 pool: the
        // F64 argument takes v0 and the F32 argument takes v1.
        assert_eq!(registers(&darwin.parameters[1]), ["d0"]);
        assert_eq!(registers(&darwin.parameters[2]), ["s1"]);
        assert_eq!(registers(&darwin.parameters[3]), ["x1"]);
        assert_eq!(registers(&darwin.parameters[4]), ["x2"]);
        assert_eq!(registers(darwin.result.as_ref().unwrap()), ["x0"]);

        // The same signature computes two different target contracts: the
        // host ABI never participates.
        assert_ne!(sysv, darwin);
    }

    #[test]
    fn register_pools_exhaust_differently_per_target() {
        let layouts = BTreeMap::new();
        let attributes = CImportCallAbi::default();

        // Seven integer arguments: the six System V integer registers run
        // out, the eight AAPCS64-like integer registers do not.
        let seven = scalar_kinds(&["I64", "I64", "I64", "I64", "I64", "I64", "I64"]);
        let sysv = contract(LINUX, &seven, &json!("Unit"), &layouts, &attributes).unwrap();
        for (index, expected) in ["rdi", "rsi", "rdx", "rcx", "r8", "r9"].iter().enumerate() {
            assert_eq!(registers(&sysv.parameters[index]), [expected.to_owned()]);
        }
        assert_eq!(sysv.parameters[6].placement, Placement::Stack);
        let darwin = contract(MACOS, &seven, &json!("Unit"), &layouts, &attributes).unwrap();
        for index in 0..7 {
            assert_eq!(registers(&darwin.parameters[index]), [format!("x{index}")]);
        }

        let win64 = |target: &str, args: &[Value], result: &Value| {
            function_abi_contract(
                target,
                WIN64_CALLING_CONVENTION,
                CALLABLE_EFFECTS_LANGUAGE_VERSION,
                args,
                result,
                &layouts,
                &attributes,
            )
        };
        let args = scalar_kinds(&["I32", "U32", "I64", "U64", "U32", "I64"]);
        let call = win64(LINUX, &args, &json!("U64")).unwrap();
        assert_eq!(
            rust_calling_convention(LINUX, call.calling_convention).unwrap(),
            "win64"
        );
        for (i, reg) in ["rcx", "rdx", "r8", "r9"].into_iter().enumerate() {
            assert_eq!(registers(&call.parameters[i]), [reg]);
        }
        assert_eq!(call.parameters[4].byte_size, 4);
        let spill = |byte_offset| Placement::StackSlot {
            byte_offset,
            byte_size: 8,
        };
        assert_eq!(call.parameters[4].placement, spill(32));
        assert_eq!(call.parameters[5].placement, spill(40));
        assert_eq!(registers(call.result.as_ref().unwrap()), ["rax"]);
        assert!(win64(LINUX, &[], &json!("Unit")).unwrap().result.is_none());
        assert!(win64(MACOS, &args, &json!("Unit")).is_err());
        for kind in ["I16", "F64", "CConstPtr<U8>", "CFunction<I32,Unit>"] {
            assert!(win64(LINUX, &[json!(kind)], &json!("Unit")).is_err());
            assert!(win64(LINUX, &[], &json!(kind)).is_err());
        }

        // The ninth floating argument exhausts both floating pools.
        let nine: Vec<Value> = (0..9).map(|_| json!("F64")).collect();
        let sysv = contract(LINUX, &nine, &json!("Unit"), &layouts, &attributes).unwrap();
        assert_eq!(registers(&sysv.parameters[7]), ["xmm7"]);
        assert_eq!(sysv.parameters[8].placement, Placement::Stack);
        let darwin = contract(MACOS, &nine, &json!("Unit"), &layouts, &attributes).unwrap();
        assert_eq!(registers(&darwin.parameters[7]), ["d7"]);
        assert_eq!(darwin.parameters[8].placement, Placement::Stack);
    }

    fn aggregate_layouts() -> BTreeMap<String, SelectedLayout> {
        let mut layouts = BTreeMap::new();
        layouts.insert(
            "three_words".into(),
            layout(
                24,
                8,
                &[0, 8, 16],
                vec![
                    member("a", ValueClass::Integer, 8),
                    member("b", ValueClass::Integer, 8),
                    member("c", ValueClass::Integer, 8),
                ],
            ),
        );
        layouts.insert(
            "two_words".into(),
            layout(
                16,
                8,
                &[0, 8],
                vec![member("a", ValueClass::Integer, 8), member("b", ValueClass::Integer, 8)],
            ),
        );
        layouts.insert(
            "two_doubles".into(),
            layout(
                16,
                8,
                &[0, 8],
                vec![member("x", ValueClass::Floating, 8), member("y", ValueClass::Floating, 8)],
            ),
        );
        layouts
    }

    #[test]
    fn aggregate_boundary_classifies_memory_versus_registers() {
        let mut layouts = aggregate_layouts();
        layouts.insert(
            "two_floats".into(),
            layout(
                8,
                4,
                &[0, 4],
                vec![member("x", ValueClass::Floating, 4), member("y", ValueClass::Floating, 4)],
            ),
        );
        layouts.insert(
            "mixed".into(),
            layout(
                16,
                8,
                &[0, 8],
                vec![member("a", ValueClass::Integer, 8), member("x", ValueClass::Floating, 8)],
            ),
        );
        let kinds = ["three_words", "two_words", "two_doubles", "two_floats", "mixed"]
            .iter().map(|hash| record_kind(hash)).collect::<Vec<_>>();
        let attributes = CImportCallAbi::default();

        // Each aggregate as the only argument of a fresh contract: the
        // canonical per-target placements at the sixteen-byte boundary.
        for (hash, sysv_placement, sysv_class, darwin_placement, darwin_class) in [
            (
                "three_words",
                Placement::Stack,
                ValueClass::Memory,
                Placement::Indirect("x0".into()),
                ValueClass::Memory,
            ),
            (
                "two_words",
                Placement::Registers(vec!["rdi".into(), "rsi".into()]),
                ValueClass::Integer,
                Placement::Registers(vec!["x0".into(), "x1".into()]),
                ValueClass::Integer,
            ),
            (
                "two_doubles",
                Placement::Registers(vec!["xmm0".into(), "xmm1".into()]),
                ValueClass::Floating,
                Placement::Registers(vec!["d0".into(), "d1".into()]),
                ValueClass::Floating,
            ),
            (
                "two_floats",
                Placement::Registers(vec!["xmm0".into()]),
                ValueClass::Floating,
                Placement::Registers(vec!["s0".into(), "s1".into()]),
                ValueClass::Floating,
            ),
            (
                "mixed",
                Placement::Registers(vec!["rdi".into(), "xmm0".into()]),
                ValueClass::Mixed,
                Placement::Registers(vec!["x0".into(), "x1".into()]),
                ValueClass::Integer,
            ),
        ] {
            let kind = record_kind(hash);
            let sysv = contract(LINUX, &[kind.clone()], &json!("Unit"), &layouts, &attributes).unwrap();
            assert_eq!(sysv.parameters[0].placement, sysv_placement, "{hash}");
            assert_eq!(sysv.parameters[0].class, sysv_class, "{hash}");
            let darwin = contract(MACOS, &[kind], &json!("Unit"), &layouts, &attributes).unwrap();
            assert_eq!(darwin.parameters[0].placement, darwin_placement, "{hash}");
            assert_eq!(darwin.parameters[0].class, darwin_class, "{hash}");
            assert_ne!(sysv.parameters[0], darwin.parameters[0], "{hash}");
        }

        // The register pools carry over between arguments: the System V
        // aggregate draws from both pools in eightbyte order, and the
        // memory-class aggregate draws nothing.
        let sysv = contract(LINUX, &kinds, &json!("Unit"), &layouts, &attributes).unwrap();
        assert_eq!(sysv.parameters[0].placement, Placement::Stack);
        assert_eq!(registers(&sysv.parameters[1]), ["rdi", "rsi"]);
        assert_eq!(registers(&sysv.parameters[2]), ["xmm0", "xmm1"]);
        // Two floats share one SSE eightbyte.
        assert_eq!(registers(&sysv.parameters[3]), ["xmm2"]);
        // An INTEGER and an SSE eightbyte pair in one aggregate.
        assert_eq!(registers(&sysv.parameters[4]), ["rdx", "xmm3"]);
        assert_eq!(sysv.parameters[4].class, ValueClass::Mixed);
    }

    #[test]
    fn results_classify_per_target_and_reserve_the_return_pointer() {
        let layouts = aggregate_layouts();
        let attributes = CImportCallAbi::default();

        // The System V hidden return pointer reserves rdi; the AAPCS64
        // indirect result register x8 never carries arguments.
        let sysv = contract(LINUX, &[json!("I64")], &record_kind("three_words"), &layouts, &attributes).unwrap();
        assert_eq!(sysv.result.as_ref().unwrap().placement, Placement::Indirect("rdi".into()));
        assert_eq!(sysv.result.as_ref().unwrap().class, ValueClass::Memory);
        assert_eq!(registers(&sysv.parameters[0]), ["rsi"]);
        let darwin = contract(MACOS, &[json!("I64")], &record_kind("three_words"), &layouts, &attributes).unwrap();
        assert_eq!(darwin.result.as_ref().unwrap().placement, Placement::Indirect("x8".into()));
        assert_eq!(registers(&darwin.parameters[0]), ["x0"]);

        let sysv = contract(LINUX, &[], &record_kind("two_words"), &layouts, &attributes).unwrap();
        assert_eq!(registers(sysv.result.as_ref().unwrap()), ["rax", "rdx"]);
        let sysv = contract(LINUX, &[], &record_kind("two_doubles"), &layouts, &attributes).unwrap();
        assert_eq!(registers(sysv.result.as_ref().unwrap()), ["xmm0", "xmm1"]);
        let darwin = contract(MACOS, &[], &record_kind("two_doubles"), &layouts, &attributes).unwrap();
        assert_eq!(registers(darwin.result.as_ref().unwrap()), ["d0", "d1"]);

        // A void result carries no value on either target.
        let sysv = contract(LINUX, &[], &json!("Unit"), &layouts, &attributes).unwrap();
        assert_eq!(sysv.result, None);
        let darwin = contract(MACOS, &[], &json!("Unit"), &layouts, &attributes).unwrap();
        assert_eq!(darwin.result, None);
    }

    #[test]
    fn borrowed_slices_pass_as_pointer_and_length_per_target() {
        let parameters = scalar_kinds(&["&mut [U8]", "ByteSlice", "Sequence<U64>"]);
        let layouts = BTreeMap::new();
        let attributes = CImportCallAbi::default();

        let sysv = contract(LINUX, &parameters, &json!("I64"), &layouts, &attributes).unwrap();
        assert_eq!(registers(&sysv.parameters[0]), ["rdi", "rsi"]);
        assert_eq!(sysv.parameters[0].byte_size, 16);
        assert_eq!(registers(&sysv.parameters[1]), ["rdx", "rcx"]);
        assert_eq!(registers(&sysv.parameters[2]), ["r8", "r9"]);

        let darwin = contract(MACOS, &parameters, &json!("I64"), &layouts, &attributes).unwrap();
        assert_eq!(registers(&darwin.parameters[0]), ["x0", "x1"]);
        assert_eq!(registers(&darwin.parameters[1]), ["x2", "x3"]);
        assert_eq!(registers(&darwin.parameters[2]), ["x4", "x5"]);

        // A pointer-only slot passes the borrowed buffer as one pointer.
        let attributes = CImportCallAbi {
            variadic_after: None,
            pointer_only: vec![0],
        };
        let darwin = contract(MACOS, &parameters, &json!("I64"), &layouts, &attributes).unwrap();
        assert_eq!(registers(&darwin.parameters[0]), ["x0"]);
        assert_eq!(darwin.parameters[0].byte_size, 8);
        assert_eq!(registers(&darwin.parameters[1]), ["x1", "x2"]);
    }

    #[test]
    fn darwin_system_pointer_and_variadic_geometry() {
        let layouts = BTreeMap::new();
        let errno = contract(MACOS, &[], &json!("CMutPtr<I32>"), &layouts, &Default::default()).unwrap();
        let ptr = errno.result.unwrap();
        assert_eq!((ptr.byte_size, ptr.byte_alignment), (8, 8));
        assert_eq!(registers(&ptr), ["x0"]);
        let args = scalar_kinds(&["ByteSlice", "I32", "I32"]);
        let abi = CImportCallAbi { variadic_after: Some(2), pointer_only: vec![0] };
        let open = contract(MACOS, &args, &json!("I32"), &layouts, &abi).unwrap();
        assert_eq!(open.formula_version, 2);
        assert_eq!(registers(&open.parameters[0]), ["x0"]);
        assert_eq!(registers(&open.parameters[1]), ["x1"]);
        assert_eq!(open.parameters[2].byte_size, 4);
        assert_eq!(open.parameters[2].placement, Placement::StackSlot { byte_offset: 0, byte_size: 8 });
        assert!(contract(LINUX, &args, &json!("I32"), &layouts, &abi).is_err());
    }

    #[test]
    fn darwin_system_descriptor_signatures_use_exact_c_slots() {
        let layouts = BTreeMap::new();
        for (role, parameters, result, pointer_only, sizes) in [
            ("close", vec!["I32"], "I32", vec![], vec![4]),
            ("get_flags", vec!["I32", "I32"], "I32", vec![], vec![4, 4]),
            ("duplicate", vec!["I32", "I32", "I32"], "I32", vec![], vec![4, 4, 4]),
            ("lseek", vec!["I32", "I64", "I32"], "I64", vec![], vec![4, 8, 4]),
            ("read", vec!["I32", "&mut [U8]"], "I64", vec![], vec![4, 16]),
            ("write", vec!["I32", "&[U8]"], "I64", vec![], vec![4, 16]),
            ("stat", vec!["ByteSlice", "MutSequence<U64>"], "I32", vec![0, 1], vec![8, 8]),
            ("fstat", vec!["I32", "MutSequence<U64>"], "I32", vec![1], vec![4, 8]),
        ] {
            let variadic_after = matches!(role, "duplicate" | "get_flags").then_some(2);
            let attributes = CImportCallAbi { variadic_after, pointer_only };
            let call = contract(MACOS, &scalar_kinds(&parameters), &json!(result), &layouts, &attributes).unwrap();
            assert_eq!(call.parameters.len(), sizes.len());
            for (i, (value, size)) in call.parameters.iter().zip(sizes).enumerate() {
                assert_eq!((value.byte_size, value.byte_alignment), (size, size.min(8)), "{role}");
                if role == "duplicate" && i == 2 {
                    assert_eq!(value.placement, Placement::StackSlot { byte_offset: 0, byte_size: 8 });
                } else if size == 16 {
                    assert_eq!(registers(value), ["x1", "x2"]);
                } else {
                    assert_eq!(registers(value), [format!("x{i}")]);
                }
            }
            let returned = call.result.unwrap();
            assert_eq!(registers(&returned), ["x0"]);
            assert_eq!(returned.byte_size, if result == "I64" { 8 } else { 4 });
        }
    }

    #[test]
    fn darwin_variadic_arguments_follow_the_named_prefix_on_the_stack() {
        let layouts = BTreeMap::new();
        let attributes = CImportCallAbi { variadic_after: Some(2), pointer_only: vec![] };
        let parameters = scalar_kinds(&["I32", "F32", "F64", "I32", "CMutPtr<I32>"]);
        let darwin = contract(MACOS, &parameters, &json!("Unit"), &layouts, &attributes).unwrap();
        assert_eq!(registers(&darwin.parameters[0]), ["x0"]);
        assert_eq!(registers(&darwin.parameters[1]), ["s0"]);
        assert_eq!(darwin.parameters[1].class, ValueClass::Floating);
        assert_eq!(darwin.parameters[2].class, ValueClass::Floating);
        assert_eq!(darwin.parameters[3].byte_size, 4);
        for (value, byte_offset) in darwin.parameters[2..].iter().zip([0, 8, 16]) {
            assert_eq!(value.placement, Placement::StackSlot { byte_offset, byte_size: 8 });
        }
        let no_tail = contract(MACOS, &parameters[..2], &json!("Unit"), &layouts, &attributes).unwrap();
        let fixed = contract(MACOS, &parameters[..2], &json!("Unit"), &layouts, &Default::default()).unwrap();
        assert_eq!(no_tail.parameters, fixed.parameters);

        // Ten named ints leave two packed four-byte spills. An eleventh
        // leaves twelve bytes, so the first anonymous slot starts at 16.
        for (prefix, start) in [(9, 8), (10, 8), (11, 16)] {
            let attributes = CImportCallAbi { variadic_after: Some(prefix), pointer_only: vec![] };
            let parameters = vec![json!("I32"); prefix + 2];
            let darwin = contract(MACOS, &parameters, &json!("Unit"), &layouts, &attributes).unwrap();
            for value in &darwin.parameters[8..prefix] {
                assert_eq!(value.placement, Placement::Stack);
            }
            assert_eq!(darwin.parameters[prefix].placement, Placement::StackSlot { byte_offset: start, byte_size: 8 });
            assert_eq!(darwin.parameters[prefix + 1].placement, Placement::StackSlot { byte_offset: start + 8, byte_size: 8 });
        }
    }

    #[test]
    fn darwin_named_homogeneous_aggregate_keeps_float_registers() {
        let layouts = BTreeMap::from([("two_doubles".into(), layout(
            16, 8, &[0, 8],
            vec![member("x", ValueClass::Floating, 8), member("y", ValueClass::Floating, 8)],
        ))]);
        let attributes = CImportCallAbi { variadic_after: Some(1), pointer_only: vec![] };
        let darwin = contract(MACOS, &[record_kind("two_doubles"), json!("I32")], &json!("Unit"), &layouts, &attributes).unwrap();
        assert_eq!(registers(&darwin.parameters[0]), ["d0", "d1"]);
        assert_eq!(darwin.parameters[1].placement, Placement::StackSlot { byte_offset: 0, byte_size: 8 });
    }

    #[test]
    fn unsupported_combinations_fail_closed() {
        let layouts = BTreeMap::new();
        let attributes = CImportCallAbi::default();

        // The ADR-047 x87 F80 and the ADR-043 small formats have no C ABI
        // representation on any target, directly or behind a pointer.
        for target in [LINUX, MACOS] {
            for kind in ["F80", "F16", "F8E4M3FN", "F8E5M2", "V2F64", "CConstPtr<F80>", "CConstPtr<F16>"] {
                let error = contract(target, &[json!(kind)], &json!("Unit"), &layouts, &attributes)
                    .unwrap_err()
                    .to_string();
                assert!(error.contains("has no supported C ABI representation"), "{kind}: {error}");
            }
        }

        // No aliases, including the Rust spelling of Win64.
        for convention in ["SysV", "aapcs64", "vectorcall", "win64", ""] {
            let error = function_abi_contract(
                LINUX,
                convention,
                CALLABLE_EFFECTS_LANGUAGE_VERSION,
                &[json!("I64")],
                &json!("Unit"),
                &layouts,
                &attributes,
            )
            .unwrap_err()
            .to_string();
            assert!(
                error.contains("unsupported foreign calling convention"),
                "{convention}: {error}"
            );
        }

        // An unregistered target fails closed; the host is never a source.
        for target in ["windows-x86_64-msvc", "", "linux-aarch64-sysv", "x86_64"] {
            let error = contract(target, &[json!("I64")], &json!("Unit"), &layouts, &attributes)
                .unwrap_err()
                .to_string();
            assert!(error.contains("unsupported target ABI profile"), "{target}: {error}");
        }

        // An aggregate without its selected layout cannot be classified.
        let error = contract(LINUX, &[record_kind("missing")], &json!("Unit"), &layouts, &attributes)
            .unwrap_err()
            .to_string();
        assert!(error.contains("missing selected layout for structure missing"), "{error}");

        // A borrowed slice has no C ABI result representation, and the raw
        // AbiResult is the macOS aarch64 raw result.
        let error = contract(LINUX, &[], &json!("&mut [U8]"), &layouts, &attributes).unwrap_err().to_string();
        assert!(error.contains("no supported C ABI representation"), "{error}");
        let error = contract(LINUX, &[], &json!("AbiResult"), &layouts, &attributes).unwrap_err().to_string();
        assert!(error.contains("the raw AbiResult is a macOS aarch64 C result"), "{error}");
        let darwin = contract(MACOS, &[], &json!("AbiResult"), &layouts, &attributes).unwrap();
        assert_eq!(registers(darwin.result.as_ref().unwrap()), ["x0"]);

        // Foreign ABI attributes are registered for macOS aarch64 only.
        let attributes = CImportCallAbi { variadic_after: Some(1), pointer_only: vec![] };
        let error = contract(LINUX, &[json!("I64"), json!("F64")], &json!("Unit"), &layouts, &attributes)
            .unwrap_err()
            .to_string();
        assert!(error.contains("explicit C call ABI is available on macOS aarch64"), "{error}");

        // A pointer-only slot must address a borrowed scalar slice.
        let attributes = CImportCallAbi { variadic_after: None, pointer_only: vec![0] };
        let error = contract(MACOS, &[json!("I64")], &json!("Unit"), &layouts, &attributes)
            .unwrap_err()
            .to_string();
        assert!(error.contains("pointer_only requires borrowed scalar slice parameters"), "{error}");
        let parameters = scalar_kinds(&["&mut [U8]", "ByteSlice"]);
        let attributes = CImportCallAbi { variadic_after: None, pointer_only: vec![2] };
        let error = contract(MACOS, &parameters, &json!("Unit"), &layouts, &attributes)
            .unwrap_err()
            .to_string();
        assert!(error.contains("pointer_only requires borrowed scalar slice parameters"), "{error}");
        let attributes = CImportCallAbi { variadic_after: None, pointer_only: vec![2, 1] };
        let error = contract(MACOS, &parameters, &json!("Unit"), &layouts, &attributes)
            .unwrap_err()
            .to_string();
        assert!(error.contains("pointer_only indices must be strictly increasing"), "{error}");

        // A variadic tail needs a fixed prefix of explicitly promoted
        // scalar or pointer types.
        let attributes = CImportCallAbi { variadic_after: Some(0), pointer_only: vec![] };
        let error = contract(MACOS, &[json!("I64")], &json!("Unit"), &layouts, &attributes)
            .unwrap_err()
            .to_string();
        assert!(error.contains("C variadic arguments require a fixed prefix"), "{error}");
        let attributes = CImportCallAbi { variadic_after: Some(3), pointer_only: vec![] };
        let error = contract(MACOS, &[json!("I64")], &json!("Unit"), &layouts, &attributes)
            .unwrap_err()
            .to_string();
        assert!(error.contains("C variadic arguments require a fixed prefix"), "{error}");
        let attributes = CImportCallAbi { variadic_after: Some(1), pointer_only: vec![] };
        let parameters = scalar_kinds(&["I64", "I8", "I8"]);
        let error = contract(MACOS, &parameters, &json!("Unit"), &layouts, &attributes)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("explicitly promoted scalar or pointer types"),
            "{error}"
        );
        // A float is never a tail kind: C promotes it to double.
        let parameters = scalar_kinds(&["I64", "F32"]);
        let error = contract(MACOS, &parameters, &json!("Unit"), &layouts, &attributes)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("explicitly promoted scalar or pointer types"),
            "{error}"
        );
        // Promoted arguments are admitted in distinct stack slots.
        let parameters = scalar_kinds(&["I64", "F64", "I32"]);
        let darwin = contract(MACOS, &parameters, &json!("Unit"), &layouts, &attributes).unwrap();
        assert_eq!(darwin.parameters[1].placement, Placement::StackSlot { byte_offset: 0, byte_size: 8 });
        assert_eq!(darwin.parameters[2].placement, Placement::StackSlot { byte_offset: 8, byte_size: 8 });
    }

    #[test]
    fn contracts_are_deterministic_pure_functions_of_the_target() {
        let parameters = scalar_kinds(&["I64", "F64"]);
        let result = json!("F64");
        let layouts = BTreeMap::new();
        let attributes = CImportCallAbi::default();
        let first = contract(LINUX, &parameters, &result, &layouts, &attributes).unwrap();
        let second = contract(LINUX, &parameters, &result, &layouts, &attributes).unwrap();
        assert_eq!(first, second);
        assert_eq!(
            serde_json::to_value(&first).unwrap(),
            serde_json::to_value(&second).unwrap()
        );
        // The formula version and the registry identity are recorded.
        assert_eq!(first.formula_version, FORMULA_VERSION);
        assert_eq!(first.target_abi, LINUX);
        let darwin = contract(MACOS, &parameters, &result, &layouts, &attributes).unwrap();
        assert_eq!(darwin.formula_version, DARWIN_FORMULA_VERSION);
        assert_ne!(first, darwin);
    }

    #[test]
    fn selected_layouts_fail_closed_on_inconsistent_input() {
        // No members.
        assert!(selected_layout(
            RecordLayout {
                field_offsets: vec![],
                size: 8,
                alignment: 8,
                internal_padding: vec![],
                trailing_padding: 0,
                array_stride: 8,
            },
            vec![],
        )
        .is_err());
        // A member count that does not cover the geometry.
        assert!(selected_layout(
            RecordLayout {
                field_offsets: vec![0, 8],
                size: 16,
                alignment: 8,
                internal_padding: vec![],
                trailing_padding: 0,
                array_stride: 16,
            },
            vec![member("a", ValueClass::Integer, 8)],
        )
        .is_err());
        // A scalar that is not a registered scalar size.
        assert!(selected_layout(
            RecordLayout {
                field_offsets: vec![0],
                size: 16,
                alignment: 8,
                internal_padding: vec![],
                trailing_padding: 0,
                array_stride: 16,
            },
            vec![member("a", ValueClass::Integer, 12)],
        )
        .is_err());
        // A nested aggregate that exceeds the parent geometry.
        let nested = layout(
            16,
            8,
            &[0, 8],
            vec![member("a", ValueClass::Integer, 8), member("b", ValueClass::Integer, 8)],
        );
        assert!(selected_layout(
            RecordLayout {
                field_offsets: vec![8],
                size: 16,
                alignment: 8,
                internal_padding: vec![],
                trailing_padding: 0,
                array_stride: 16,
            },
            vec![SelectedMember {
                name: "inner".into(),
                kind: SelectedMemberKind::Aggregate { layout: Box::new(nested) },
            }],
        )
        .is_err());
    }

    #[test]
    fn function_pointer_contracts_preserve_the_passing_rules() {
        // Reproducible: the same spelling computes the same contract, and
        // the argument rules come from the target, not from the spelling.
        let expected = function_pointer_contract(LINUX, C_CALLING_CONVENTION, CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<I64,F64,Unit>").unwrap();
        assert_eq!(
            function_pointer_contract(LINUX, C_CALLING_CONVENTION, CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<I64,F64,Unit>").unwrap(),
            expected
        );
        assert_eq!(expected.target_abi, LINUX);
        assert_eq!(expected.calling_convention, C_CALLING_CONVENTION);
        assert_eq!(expected.parameters.len(), 2);
        assert_eq!(registers(&expected.parameters[0]), ["rdi"]);
        assert_eq!(registers(&expected.parameters[1]), ["xmm0"]);
        assert_eq!(expected.result, None);

        // A pointer result is one integer word on each target.
        let pointer = function_pointer_contract(LINUX, C_CALLING_CONVENTION, CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<CConstPtr<U8>,CConstPtr<U8>>").unwrap();
        assert_eq!(registers(&pointer.parameters[0]), ["rdi"]);
        assert_eq!(registers(pointer.result.as_ref().unwrap()), ["rax"]);

        // ABI-equal spellings with different types stay compatible:
        // compatibility is the computed contract, never the spelling.
        let unsigned = function_pointer_contract(LINUX, C_CALLING_CONVENTION, CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<U64,F64,Unit>").unwrap();
        require_callback_compatibility(&expected, C_CALLING_CONVENTION, &unsigned).unwrap();

        // The same spelling on the other target computes the other rules.
        let darwin = function_pointer_contract(MACOS, C_CALLING_CONVENTION, CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<I64,F64,Unit>").unwrap();
        assert_eq!(registers(&darwin.parameters[0]), ["x0"]);
        assert_eq!(registers(&darwin.parameters[1]), ["d0"]);
        assert_ne!(expected, darwin);
    }

    #[test]
    fn callback_aggregate_pins_are_required_in_both_directions() {
        let decl = "ab".repeat(32);
        let pin = "cd".repeat(32);
        let record = format!("Structure<{decl}:{pin}>");
        let input = format!("CFunction<{record},Unit>");
        let output = format!("CFunction<I32,{record}>");
        let mut selected = layout(8, 8, &[0], vec![member("f", ValueClass::Floating, 8)]);
        let classify = |abi, selected: &SelectedLayout| contract(
            abi, &[json!(input)], &json!(output), &BTreeMap::from([(decl.clone(), selected.clone())]),
            &Default::default());
        assert!(classify(LINUX, &selected).is_err());
        selected.pins = Some((decl.clone(), "ff".repeat(32)));
        assert!(classify(LINUX, &selected).is_err());
        selected.pins = Some((decl.clone(), pin.clone()));
        let outer = classify(LINUX, &selected).unwrap();
        assert_eq!(registers(&outer.parameters[0]), ["rdi"]);
        assert_eq!(registers(&outer.callbacks[0].contract.parameters[0]), ["xmm0"]);
        assert_eq!(registers(outer.callbacks[1].contract.result.as_ref().unwrap()), ["xmm0"]);
        assert!(classify(MACOS, &selected).is_err());
        for operand in [format!("Structure<{decl}>"), format!("Structure<{}:{pin}>", decl.to_uppercase()),
            format!("&{record}"), format!("CMutPtr<{record}>"), format!("CFunction<{record}>")] {
            assert!(c_function_type(CALLABLE_EFFECTS_LANGUAGE_VERSION, &format!("CFunction<{operand},Unit>")).is_none());
        }
    }

    #[test]
    fn callbacks_reject_convention_mismatch_and_incompatible_contracts() {
        let expected = function_pointer_contract(LINUX, C_CALLING_CONVENTION, CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<I64,Unit>").unwrap();
        assert!(function_pointer_contract(
            LINUX,
            WIN64_CALLING_CONVENTION,
            CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "CFunction<I64,Unit>",
        )
        .is_err());

        // No layout is carried in these name-only spellings. A record
        // on the enclosing C call cannot implicitly supply that missing pin.
        for unsupported in ["CFunction<Structure<vendor.Pair>,I32>", "CFunction<I32,Structure<vendor.Pair>>"] {
            assert!(function_pointer_contract(LINUX, "C", CALLABLE_EFFECTS_LANGUAGE_VERSION, unsupported).is_err());
        }

        // The outer pointer register alone cannot distinguish these surfaces.
        for target in [LINUX, MACOS] {
            let classify = |parameter: &str, result: &str| {
                contract(target, &[json!(parameter)], &json!(result), &BTreeMap::new(), &Default::default()).unwrap()
            };
            let ty = "CFunction<CConstPtr<U8>,I32>";
            let outer = classify(ty, ty);
            assert_eq!(outer.callbacks.len(), 2);
            assert_eq!(outer.callbacks[0].slot, CallbackSlot::Parameter(0));
            assert_eq!(outer.callbacks[1].slot, CallbackSlot::Result);
            for callback in &outer.callbacks {
                assert_eq!(callback.contract.target_abi, target);
                assert_eq!(callback.contract.calling_convention, "C");
                check_callback_boundary(&callback.contract, target, "C", CALLABLE_EFFECTS_LANGUAGE_VERSION, ty).unwrap();
            }
            for other in ["CFunction<CMutPtr<U8>,I32>", "CFunction<F64,I32>", "CConstPtr<U8>"] {
                for changed in [classify(other, ty), classify(ty, other)] {
                    assert_eq!(outer.parameters, changed.parameters);
                    assert_eq!(outer.result, changed.result);
                    assert!(require_callback_compatibility(&outer, "C", &changed).is_err());
                }
            }
            let mut unregistered = outer.clone();
            unregistered.calling_convention = "SysV";
            assert!(require_callback_compatibility(&unregistered, "SysV", &unregistered).is_err());
        }

        // A declared convention that differs from the expected convention
        // fails closed instead of being treated as C: the boundary
        // computation rejects a non-C convention by the registry rule, and
        // the compatibility check rejects a declared convention that
        // differs from the expected contract's convention.
        let error = check_callback_boundary(&expected, LINUX, "SysV", CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<I64,Unit>")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("unsupported foreign calling convention SysV"),
            "{error}"
        );
        let actual = function_pointer_contract(LINUX, C_CALLING_CONVENTION, CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<I64,Unit>").unwrap();
        let error = require_callback_compatibility(&expected, "SysV", &actual).unwrap_err().to_string();
        assert!(
            error.contains("callback calling convention SysV does not match the expected convention C"),
            "{error}"
        );
        assert!(require_callback_compatibility(&expected, "aapcs64", &expected).is_err());
        assert!(
            function_pointer_contract(LINUX, "SysV", CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<I64,Unit>").is_err()
        );

        // A floating result instead of void differs.
        let error = check_callback_boundary(&expected, LINUX, C_CALLING_CONVENTION, CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<I64,F64>")
            .unwrap_err()
            .to_string();
        assert!(error.contains("callback result passes as"), "{error}");

        // An argument count differs.
        let error = check_callback_boundary(&expected, LINUX, C_CALLING_CONVENTION, CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<I64,I64,Unit>")
            .unwrap_err()
            .to_string();
        assert!(error.contains("callback argument count 2 does not match the expected argument count 1"), "{error}");

        // An integer-class argument instead of a floating argument differs.
        let error = check_callback_boundary(&expected, LINUX, C_CALLING_CONVENTION, CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<F64,Unit>")
            .unwrap_err()
            .to_string();
        assert!(error.contains("callback argument 0 passes as"), "{error}");

        // A different target never matches.
        let error = require_callback_compatibility(&expected, C_CALLING_CONVENTION,
            &function_pointer_contract(MACOS, C_CALLING_CONVENTION, CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<I64,Unit>").unwrap())
            .unwrap_err()
            .to_string();
        assert!(error.contains("callback ABI target macos-aarch64-c does not match the expected target linux-x86_64-sysv"), "{error}");

        // Equal-size aggregates with permuted fields classify differently,
        // so the callback is rejected; the identical layout passes.
        let mut layouts = BTreeMap::new();
        layouts.insert(
            "mixed".into(),
            layout(
                16,
                8,
                &[0, 8],
                vec![member("a", ValueClass::Integer, 8), member("x", ValueClass::Floating, 8)],
            ),
        );
        layouts.insert(
            "swapped".into(),
            layout(
                16,
                8,
                &[0, 8],
                vec![member("x", ValueClass::Floating, 8), member("a", ValueClass::Integer, 8)],
            ),
        );
        let attributes = CImportCallAbi::default();
        let expected_signature =
            contract(LINUX, &[record_kind("mixed")], &json!("Unit"), &layouts, &attributes).unwrap();
        let actual_signature =
            contract(LINUX, &[record_kind("swapped")], &json!("Unit"), &layouts, &attributes).unwrap();
        let error = require_callback_compatibility(&expected_signature, C_CALLING_CONVENTION, &actual_signature)
            .unwrap_err()
            .to_string();
        assert!(error.contains("callback argument 0 passes as"), "{error}");
        require_callback_compatibility(&expected_signature, C_CALLING_CONVENTION, &expected_signature).unwrap();
    }

    #[test]
    fn function_pointer_grammar_rejects_unregistered_surfaces() {
        // Nested function pointers leave the c_function_type grammar.
        let error = function_pointer_contract(
            LINUX,
            C_CALLING_CONVENTION,
            CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "CFunction<I32,CFunction<I32,Unit>,Unit>",
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("has no supported C ABI representation"), "{error}");

        // A function pointer on an edition without indirect types.
        let error = function_pointer_contract(LINUX, C_CALLING_CONVENTION, "1.5.6.0.0", "CFunction<I64,Unit>")
            .unwrap_err()
            .to_string();
        assert!(error.contains("has no supported C ABI representation"), "{error}");

        // An unregistered target fails before any rule is applied.
        assert!(
            function_pointer_contract("windows-x86_64-msvc", C_CALLING_CONVENTION, CALLABLE_EFFECTS_LANGUAGE_VERSION, "CFunction<I64,Unit>")
                .is_err()
        );
    }
}
