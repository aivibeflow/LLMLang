//! Declarations for hosted C ABI boundaries.

use super::{invalid, Manifest, Result, CALLABLE_EFFECTS_LANGUAGE_VERSION};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const LINUX_X86_64_C_ABI: &str = "linux-x86_64-sysv";
pub const MACOS_AARCH64_C_ABI: &str = "macos-aarch64-c";

/// Mutability of a borrowed byte slice passed to C as pointer and length.
pub fn c_byte_slice(kind: &Value) -> Option<bool> {
    match kind.as_str() {
        Some("ByteSlice" | "&[U8]") => Some(false),
        Some("&mut [U8]") => Some(true),
        _ if kind["type"]["slice"] == "U8" => match kind["borrow"].as_str() {
            Some("shared") => Some(false),
            Some("exclusive") => Some(true),
            _ => None,
        },
        _ => None,
    }
}

/// Scalar sequence buffers that can cross the ABI as a single pointer.
pub fn c_import_slice(kind: &Value) -> Option<(&str, bool)> {
    if let Some(mutable) = c_byte_slice(kind) {
        return Some(("U8", mutable));
    }
    let name = kind.as_str()?.strip_suffix('>')?;
    let (constructor, element) = name.split_once('<')?;
    super::scalar_integer_kind(element)?;
    match constructor {
        "MutSequence" => Some((element, true)),
        "Sequence" => Some((element, false)),
        _ => None,
    }
}

pub fn c_pointer_constructor(name: &str) -> bool {
    matches!(name, "CConstPtr" | "CMutPtr")
}

/// Pointee and mutability of a nullable C data pointer.
pub fn c_pointer_type<'a>(version: &str, spelling: &'a str) -> Option<(&'a str, bool)> {
    if version != CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return None;
    }
    let (constructor, inner) = spelling.split_once('<')?;
    let pointee = inner.strip_suffix('>')?;
    let mutable = match constructor {
        "CConstPtr" => false,
        "CMutPtr" => true,
        _ => return None,
    };
    if pointee != "Void" && !(mutable && pointee == "CMutPtr<Void>") {
        c_scalar_type(pointee)?;
    }
    Some((pointee, mutable))
}

/// The declaration supplies the field types, the layout pins their target representation.
/// A name, an unpinned declaration or a borrowed type is never a by-value operand.
pub fn c_callback_record(operand: &str) -> Option<(&str, &str)> {
    let (record, layout) = operand.strip_prefix("Structure<")?.strip_suffix('>')?.split_once(':')?;
    (super::structure::exact_digest(record) && super::structure::exact_digest(layout))
        .then_some((record, layout))
}

/// Enumerate callback-only dependencies without changing the outer pointer ABI.
pub fn callback_records(kind: &Value) -> impl Iterator<Item = (&str, &str)> {
    kind.as_str().and_then(|s| c_function_type(CALLABLE_EFFECTS_LANGUAGE_VERSION, s))
        .into_iter().flat_map(|(inputs, result)| inputs.into_iter().chain([result]))
        .filter_map(c_callback_record)
}

/// Ordered parameter types and result of a nullable System V function pointer.
pub fn c_function_type<'a>(version: &str, spelling: &'a str) -> Option<(Vec<&'a str>, &'a str)> {
    if version != CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return None;
    }
    let contents = spelling.strip_prefix("CFunction<")?.strip_suffix('>')?;
    let abi_type = |name| c_scalar_type(name).is_some() || c_pointer_type(version, name).is_some()
        || c_callback_record(name).is_some();
    let mut operands: Vec<_> = contents.split(',').collect();
    let result = operands.pop()?;
    if (result == "Unit" || abi_type(result)) && operands.iter().copied().all(abi_type) {
        Some((operands, result))
    } else {
        None
    }
}

pub fn is_c_indirect_type(version: &str, kind: &str) -> bool {
    c_pointer_type(version, kind).is_some() || c_function_type(version, kind).is_some()
}

pub fn c_pointer_signature(version: &str, typed: &Value) -> bool {
    typed["parameters"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|parameter| &parameter["type"])
        .chain([&typed["result"]])
        .filter_map(Value::as_str)
        .any(|kind| is_c_indirect_type(version, kind))
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CExport {
    pub abi: String,
    pub symbol: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<CSignature>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CImport {
    pub abi: String,
    pub symbol: String,
    pub linkage: CImportLinkage,
    pub library: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<CImportEffect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_abi: Option<CImportCallAbi>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<CSignature>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CImportProvider {
    pub abi: String,
    pub linkage: CImportLinkage,
    pub library: String,
}

impl CImportProvider {
    pub fn target(&self) -> Result<(&'static str, &'static str)> {
        import_target(&self.abi)
    }

    /// Validate a provider for the historical inline or IMPORTS encoding.
    pub fn validate(&self, manifest: &Manifest) -> Result<()> {
        if self.linkage == CImportLinkage::StagedShared {
            return Err(invalid("historical C imports cannot declare staged shared linkage"));
        }
        self.validate_resolved(manifest)
    }

    fn validate_resolved(&self, manifest: &Manifest) -> Result<()> {
        if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION {
            return Err(invalid("C imports require the callable-effects edition"));
        }
        self.target()?;
        match self.linkage {
            CImportLinkage::StagedShared if self.abi != LINUX_X86_64_C_ABI => {
                Err(invalid("staged shared C imports require the Linux x86_64 ABI"))
            }
            CImportLinkage::StaticArchive | CImportLinkage::StagedShared => {
                validate_staged_provider_library(&self.library)
            }
            CImportLinkage::SystemLibrary => validate_system_provider_library(&self.abi, &self.library),
        }
    }
}

/// Staged archives and shared libraries use the same filename-safe
/// `lib{name}` stem in discovery and lowering.
pub(crate) fn validate_staged_provider_library(library: &str) -> Result<()> {
    if library.bytes().all(|b| b.is_ascii_alphanumeric() || b"_+-.".contains(&b))
        && library.bytes().any(|b| b.is_ascii_alphanumeric())
    {
        Ok(())
    } else {
        Err(invalid("C import requires a library name compatible with its ABI and linkage"))
    }
}

/// System SDK provider rule of the historical provider records, shared with
/// the unified candidate model: system libraries are shared SDK providers on
/// macOS aarch64 only.
pub(crate) fn validate_system_provider_library(abi: &str, library: &str) -> Result<()> {
    if abi == MACOS_AARCH64_C_ABI && !library.is_empty()
        && library.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        Ok(())
    } else {
        Err(invalid("C import requires a library name compatible with its ABI and linkage"))
    }
}

pub(crate) fn import_target(abi: &str) -> Result<(&'static str, &'static str)> {
    match abi {
        LINUX_X86_64_C_ABI => Ok(("x86_64", "linux")),
        MACOS_AARCH64_C_ABI => Ok(("aarch64", "macos")),
        _ => Err(invalid("unknown C import ABI")),
    }
}

fn validate_symbol(symbol: &str) -> Result<()> {
    let mut bytes = symbol.bytes();
    if bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        Ok(())
    } else {
        Err(invalid("invalid C import symbol"))
    }
}

pub const FOREIGN_EFFECT_RULE: &str = "foreign_effect";
pub const FOREIGN_ABI_RULE: &str = "foreign_abi";

/// Native argument layout of an unsafe C import, pinned by its foreign contract.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CImportCallAbi {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variadic_after: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pointer_only: Vec<usize>,
}

pub(crate) fn read_call_abi(slot: &mut Option<CImportCallAbi>, predicate: &Value) -> Result<()> {
    let abi: CImportCallAbi = serde_json::from_value(predicate.clone())?;
    if serde_json::to_value(&abi)? != *predicate
        || abi.pointer_only.windows(2).any(|pair| pair[0] >= pair[1])
        || (abi.pointer_only.is_empty() && abi.variadic_after.is_none())
    {
        return Err(invalid("foreign ABI options must be canonical and nonempty"));
    }
    if slot.replace(abi).is_some() {
        return Err(invalid("a foreign contract may specify one C call ABI"));
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ForeignFunctionBody {
    pub import_hash: String,
    pub symbol: String,
}

pub(crate) fn foreign_body(body: &Value) -> Result<Option<ForeignFunctionBody>> {
    let Some(value) = body.get("foreign") else { return Ok(None) };
    if body.as_object().is_none_or(|fields| fields.len() != 1) {
        // The canonical AST envelope family carries the encoding version
        // beside the foreign object (ADR-074, U-FN-1): the unified-profile
        // foreign declaration is that envelope, not a V17 import reference,
        // so it is not a historical C import and the historical consumers
        // treat it as no foreign body at all. Any other shape stays invalid.
        if body.as_object().is_some_and(|fields| {
            fields.len() == 2
                && fields.contains_key("encoding_version")
                && crate::unified_imports::ForeignDeclaration::from_body(body).is_ok()
        }) {
            return Ok(None);
        }
        return Err(invalid("canonical body must select one implementation"));
    }
    let foreign: ForeignFunctionBody = serde_json::from_value(value.clone())?;
    super::check_hash(&foreign.import_hash)?;
    validate_symbol(&foreign.symbol)?;
    Ok(Some(foreign))
}

pub(crate) fn read_effect(slot: &mut Option<CImportEffect>, predicate: &Value) -> Result<()> {
    let value = serde_json::from_value::<CImportEffect>(predicate.clone())?;
    if slot.replace(value).is_some() {
        return Err(invalid("a foreign contract may declare one C import effect"));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CImportLinkage {
    StaticArchive,
    SystemLibrary,
    /// Build-time result of unified artifact selection. Historical rows
    /// cannot encode this linkage as an input.
    #[serde(skip_deserializing)]
    StagedShared,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CImportEffect {
    AcquireDescriptor,
    CloseDescriptor,
    ReadPrefix,
}

impl CImport {
    pub fn target(&self) -> Result<(&'static str, &'static str)> {
        import_target(&self.abi)
    }

    pub fn provider(&self) -> CImportProvider {
        CImportProvider {
            abi: self.abi.clone(), linkage: self.linkage,
            library: self.library.clone(),
        }
    }

    /// Resolve an exact provider and symbol into the emitted import, with
    /// the recorded foreign contract rules of the provided contract: the
    /// ownership effect and the explicit call ABI options. This is the one
    /// admission point of the emitted call surface, shared by the
    /// historical build path and the unified foreign envelope consumption.
    pub fn resolve(
        manifest: &Manifest, provider: CImportProvider, symbol: String,
        effect: Option<CImportEffect>, call_abi: Option<CImportCallAbi>, scope: (&str, &str),
    ) -> Result<Self> {
        provider.validate_resolved(manifest)?;
        let import = Self {
            abi: provider.abi, symbol, linkage: provider.linkage,
            library: provider.library,
            effect, call_abi, signature: None,
        };
        import.validate_call(scope)?;
        Ok(import)
    }

    fn validate_call(&self, scope: (&str, &str)) -> Result<()> {
        if self.target()? != scope {
            return Err(invalid("C imports require an admitted ABI and its exact function target"));
        }
        validate_symbol(&self.symbol)?;
        let system = matches!(self.linkage, CImportLinkage::SystemLibrary);
        if self.effect.is_some() && self.abi != MACOS_AARCH64_C_ABI {
            return Err(invalid("C import effects require a macOS aarch64 C provider"));
        }
        if system && self.effect.is_some() {
            let effect = match (self.library.as_str(), self.symbol.as_str()) {
                ("System", "open" | "fcntl") => CImportEffect::AcquireDescriptor,
                ("System", "close") => CImportEffect::CloseDescriptor,
                ("System", "read") => CImportEffect::ReadPrefix,
                _ => return Err(invalid("unrecognized system C import effect")),
            };
            if self.effect != Some(effect) {
                return Err(invalid("system C import effect does not match its symbol"));
            }
        }
        if self.call_abi.is_some() && self.abi != MACOS_AARCH64_C_ABI {
            return Err(invalid("explicit C call ABI is available on macOS aarch64"));
        }
        Ok(())
    }

    pub fn from_value(manifest: &Manifest, value: &Value, scope: (&str, &str)) -> Result<Self> {
        let import: Self = serde_json::from_value(value.clone())?;
        if import.call_abi.is_some() {
            return Err(invalid("this C declaration requires an imports table reference"));
        }
        import.provider().validate(manifest)?;
        import.validate_call(scope)?;
        if let Some(signature) = &import.signature {
            signature.validate_parameter_names()?;
        }
        Ok(import)
    }

    pub fn check_signature(&self, signature: &super::FunctionSignature) -> Result<()> {
        if signature.callable_kind() != super::CallableKind::Synchronous
            || signature.typed.get("type_parameters").is_some()
        {
            return Err(invalid(
                "C imports require an ordinary concrete synchronous signature",
            ));
        }
        let parameters = signature.typed["parameters"]
            .as_array()
            .ok_or_else(|| invalid("C import requires ordered parameters"))?;
        let aliases = self.signature.as_ref();
        if aliases.is_some_and(|aliases| aliases.parameters.len() != parameters.len()) {
            return Err(invalid(
                "C import parameter count does not match the signature",
            ));
        }
        let darwin = self.abi == MACOS_AARCH64_C_ABI;
        let check_type = |kind: &Value, alias: Option<CTypeAlias>, parameter: bool| -> Result<()> {
            let name = kind.as_str();
            if let Some(alias) = alias {
                let (spelling, expected) = if darwin && matches!(alias, CTypeAlias::ModeT) {
                    ("mode_t", "U16")
                } else {
                    alias.linux_x86_64()
                };
                if name == Some(expected) {
                    return Ok(());
                }
                return Err(invalid(format!("C type {spelling} requires LLMLang {expected} for {}", self.abi)));
            }
            let scalar = name.is_some_and(|name| {
                name == "Bool"
                    || super::scalar_integer_kind(name).is_some()
                    || is_c_indirect_type(CALLABLE_EFFECTS_LANGUAGE_VERSION, name)
            });
            let supported = if darwin {
                scalar || matches!(name, Some("F32" | "F64"))
                    || (parameter && c_byte_slice(kind).is_some())
                    || (!parameter && matches!(name, Some("AbiResult" | "Unit")))
            } else {
                scalar || kind.get("struct_impl_hash").is_some_and(Value::is_string)
            };
            if !supported {
                return Err(invalid(format!("unsupported C import type {kind}")));
            }
            Ok(())
        };
        for (index, parameter) in parameters.iter().enumerate() {
            if self.call_abi.as_ref().is_some_and(|abi| abi.pointer_only.contains(&index))
                && c_import_slice(&parameter["type"]).is_some()
            {
                continue;
            }
            check_type(
                &parameter["type"],
                aliases.and_then(|aliases| aliases.parameters[index].alias()),
                true,
            )?;
        }
        if let Some(abi) = &self.call_abi {
            if abi.pointer_only.iter().any(|&index| {
                parameters.get(index).is_none_or(|parameter| c_import_slice(&parameter["type"]).is_none())
            }) {
                return Err(invalid("pointer_only requires borrowed scalar slice parameters"));
            }
            if let Some(after) = abi.variadic_after {
                if after == 0 || after > parameters.len() || parameters[after..].iter().any(|parameter| {
                    let kind = parameter["type"].as_str().unwrap_or_default();
                    !matches!(kind, "I32" | "U32" | "I64" | "U64" | "F64")
                        && c_pointer_type(CALLABLE_EFFECTS_LANGUAGE_VERSION, kind).is_none()
                }) {
                    return Err(invalid("C variadic arguments require a fixed prefix and explicitly promoted scalar or pointer types"));
                }
            }
        }
        let result = &signature.typed["result"];
        check_type(result, aliases.and_then(|aliases| aliases.result), false)?;
        let mutable_slices = parameters.iter()
            .filter(|parameter| c_byte_slice(&parameter["type"]) == Some(true)).count();
        let has_slice = parameters.iter().any(|parameter| c_byte_slice(&parameter["type"]).is_some());
        if (has_slice || self.effect.is_some() || self.call_abi.is_some()) && signature.typed["safety"] != "unsafe" {
            return Err(invalid("C imports with borrowed slices or native effects must be explicitly unsafe"));
        }
        let valid_effect = if matches!(self.linkage, CImportLinkage::SystemLibrary) && self.effect.is_some() {
            let kinds = parameters.iter().map(|parameter| parameter["type"].as_str().unwrap_or_default())
                .collect::<Vec<_>>();
            let abi = self.call_abi.as_ref();
            match self.symbol.as_str() {
                "open" => result == "I32" && kinds == ["ByteSlice", "I32", "I32"]
                    && abi.is_some_and(|abi| abi.pointer_only == [0] && abi.variadic_after == Some(2)),
                "fcntl" => result == "I32" && kinds == ["I32", "I32", "I32"]
                    && abi.is_some_and(|abi| abi.pointer_only.is_empty() && abi.variadic_after == Some(2)),
                "close" => result == "I32" && kinds == ["I32"] && abi.is_none(),
                "read" => result == "I64" && kinds == ["I32", "&mut [U8]"] && abi.is_none(),
                _ => false,
            }
        } else {
            match self.effect {
                None => true,
                Some(CImportEffect::AcquireDescriptor) => result == "AbiResult",
                Some(CImportEffect::CloseDescriptor) => result == "AbiResult"
                    && matches!(parameters.as_slice(), [fd] if fd["type"] == "I32"),
                Some(CImportEffect::ReadPrefix) => result == "AbiResult" && mutable_slices == 1,
            }
        };
        if !valid_effect {
            return Err(invalid("C import signature does not match the declared effect"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CSignature {
    pub parameters: Vec<CParameter>,
    pub result: Option<CTypeAlias>,
}

impl CSignature {
    fn validate_parameter_names(&self) -> Result<()> {
        let mut names = std::collections::BTreeSet::new();
        for (index, parameter) in self.parameters.iter().enumerate() {
            let name = parameter.name().map(str::to_owned).unwrap_or_else(|| format!("arg_{index}"));
            if !is_c_parameter_name(&name) || !names.insert(name.clone()) {
                return Err(invalid(format!("invalid or duplicate C parameter name {name:?}")));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum CParameter {
    Named(NamedCParameter),
    Alias(Option<CTypeAlias>),
}

impl CParameter {
    pub fn alias(&self) -> Option<CTypeAlias> {
        match self {
            Self::Named(parameter) => parameter.alias,
            Self::Alias(alias) => *alias,
        }
    }

    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Named(parameter) => Some(&parameter.name),
            Self::Alias(_) => None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NamedCParameter {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias: Option<CTypeAlias>,
}

pub(crate) fn is_c_parameter_name(name: &str) -> bool {
    const C_KEYWORDS: &[&str] = &[
        "_Alignas", "_Alignof", "_Atomic", "_Bool", "_Complex", "_Generic", "_Imaginary",
        "_Noreturn", "_Static_assert", "_Thread_local", "auto", "bool", "break", "case",
        "char", "const", "continue", "default", "do", "double", "else", "enum", "extern",
        "false", "float", "for", "goto", "if", "inline", "int", "long", "register",
        "restrict", "return", "short", "signed", "sizeof", "static", "struct", "switch",
        "true", "typedef", "union", "unsigned", "void", "volatile", "while",
    ];
    let mut bytes = name.bytes();
    bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        && !C_KEYWORDS.contains(&name)
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CTypeAlias {
    Int,
    #[serde(rename = "size_t")]
    Size,
    #[serde(rename = "ssize_t")]
    SignedSize,
    OffT,
    ModeT,
    IntPtr,
    VoidPtr,
    ConstVoidPtr,
    ConstCharPtr,
}

impl CTypeAlias {
    /// Spellings and language types for the accepted Linux System V profile.
    pub fn linux_x86_64(self) -> (&'static str, &'static str) {
        match self {
            Self::Int => ("int", "I32"),
            Self::Size => ("size_t", "U64"),
            Self::SignedSize => ("ssize_t", "I64"),
            Self::OffT => ("off_t", "I64"),
            Self::ModeT => ("mode_t", "U32"),
            Self::IntPtr => ("int *", "CMutPtr<I32>"),
            Self::VoidPtr => ("void *", "CMutPtr<U8>"),
            Self::ConstVoidPtr => ("const void *", "CConstPtr<U8>"),
            Self::ConstCharPtr => ("const char *", "CConstPtr<U8>"),
        }
    }
}

impl CExport {
    pub fn from_value(manifest: &Manifest, value: &Value) -> Result<Self> {
        let export: Self = serde_json::from_value(value.clone())?;
        if !matches!(
            manifest.language_version.as_str(),
            CALLABLE_EFFECTS_LANGUAGE_VERSION | super::EXACT_LAYOUTS_LANGUAGE_VERSION
        ) {
            return Err(invalid("C exports require an edition with native C ABI declarations"));
        }
        export.validate_declaration()?;
        Ok(export)
    }

    pub(crate) fn validate_declaration(&self) -> Result<()> {
        if self.abi != LINUX_X86_64_C_ABI {
            return Err(invalid("unsupported C export ABI"));
        }
        // The hosted artifact links a host runtime. Its symbols need a distinct namespace.
        if !self
            .symbol
            .strip_prefix("llmlang_c_")
            .is_some_and(|suffix| {
                !suffix.is_empty()
                    && suffix
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            })
        {
            return Err(invalid(
                "hosted C export symbols must start with llmlang_c_",
            ));
        }
        if let Some(signature) = &self.signature {
            signature.validate_parameter_names()?;
        }
        Ok(())
    }
}

/// C spelling, size and alignment of a scalar under the initial target profile.
pub fn c_scalar_type(kind: &str) -> Option<(&'static str, u64, u64)> {
    let (spelling, bytes) = match kind {
        "Bool" => ("bool", 1),
        "I8" => ("int8_t", 1),
        "U8" => ("uint8_t", 1),
        "I16" => ("int16_t", 2),
        "U16" => ("uint16_t", 2),
        "I32" => ("int32_t", 4),
        "U32" => ("uint32_t", 4),
        "I64" => ("int64_t", 8),
        "U64" => ("uint64_t", 8),
        "F32" => ("float", 4),
        "F64" => ("double", 8),
        _ => return None,
    };
    Some((spelling, bytes, bytes))
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Padding {
    pub offset: u64,
    pub size: u64,
}

/// Record storage under the initial C ABI. Calling convention is resolved separately.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct RecordLayout {
    pub field_offsets: Vec<u64>,
    pub size: u64,
    pub alignment: u64,
    pub internal_padding: Vec<Padding>,
    pub trailing_padding: u64,
    pub array_stride: u64,
}

pub(crate) fn record_layout(fields: impl IntoIterator<Item = (u64, u64)>) -> Result<RecordLayout> {
    fn align(offset: u64, alignment: u64) -> Result<u64> {
        offset
            .checked_add(alignment - 1)
            .map(|padded| padded & !(alignment - 1))
            .ok_or_else(|| invalid("C record layout overflows the address space"))
    }
    let mut field_offsets = Vec::new();
    let mut internal_padding = Vec::new();
    let mut end = 0;
    let mut alignment = 1;
    for (size, field_alignment) in fields {
        let offset = align(end, field_alignment)?;
        if offset != end {
            internal_padding.push(Padding {
                offset: end,
                size: offset - end,
            });
        }
        field_offsets.push(offset);
        end = offset
            .checked_add(size)
            .ok_or_else(|| invalid("C record size overflows the address space"))?;
        alignment = alignment.max(field_alignment);
    }
    let size = align(end, alignment)?;
    Ok(RecordLayout {
        field_offsets,
        size,
        alignment,
        internal_padding,
        trailing_padding: size - end,
        array_stride: size,
    })
}

pub(crate) fn import_hash(provider: &Value) -> Result<String> {
    super::content_hash("llmlang-c-import-provider/v1", provider)
}

pub(crate) fn check_import_row(manifest: &Manifest, hash: &str, provider: &Value) -> Result<CImportProvider> {
    let decoded: CImportProvider = serde_json::from_value(provider.clone())?;
    decoded.validate(manifest)?;
    if serde_json::to_value(&decoded)? != *provider || import_hash(provider)? != hash {
        return Err(invalid("C import provider or identity is not canonical"));
    }
    Ok(decoded)
}

impl super::Package {
    pub fn stage_c_import(&mut self, provider: &CImportProvider) -> Result<String> {
        provider.validate(&self.manifest)?;
        let provider = serde_json::to_value(provider)?;
        let hash = import_hash(&provider)?;
        let rows = self.tables.entry("imports".into()).or_default();
        let row = serde_json::json!({"import_hash": hash, "provider": provider});
        if rows.entry(hash.clone()).or_insert_with(|| row.clone()) != &row {
            return Err(invalid("conflicting C import identity"));
        }
        Ok(hash)
    }

    pub fn foreign_effect(&self, contract: &str) -> Result<Option<CImportEffect>> {
        let prefix = format!("{contract}:");
        let mut effect = None;
        for (_, row) in self.tables["contract_rules"].range(prefix.clone()..)
            .take_while(|(key, _)| key.starts_with(&prefix))
        {
            if row["kind"] == FOREIGN_EFFECT_RULE {
                read_effect(&mut effect, &row["predicate"])?;
            }
        }
        Ok(effect)
    }

    /// The explicit call ABI options recorded for one provided contract,
    /// read with the same prefix scan and canonicality checks the
    /// `foreign_effect` primitive applies.
    pub fn foreign_call_abi(&self, contract: &str) -> Result<Option<CImportCallAbi>> {
        let prefix = format!("{contract}:");
        let mut abi = None;
        for (_, row) in self.tables["contract_rules"].range(prefix.clone()..)
            .take_while(|(key, _)| key.starts_with(&prefix))
        {
            if row["kind"] == FOREIGN_ABI_RULE {
                read_call_abi(&mut abi, &row["predicate"])?;
            }
        }
        Ok(abi)
    }

    /// Resolve an exact provider and symbol. v15 snapshots keep the inline declaration.
    pub fn c_import(&self, function: &Value) -> Result<Option<CImport>> {
        if let Some(foreign) = foreign_body(&function["canonical_body"])? {
            if function.get("c_import").is_some() {
                return Err(invalid("imported function also declares an inline import"));
            }
            let scope = super::target_scope(function)?;
            let row = self.tables.get("imports").and_then(|rows| rows.get(&foreign.import_hash))
                .ok_or_else(|| invalid(format!("missing C import {}", foreign.import_hash)))?;
            let provider = check_import_row(&self.manifest, &foreign.import_hash, &row["provider"])?;
            let contract = function["provided_contract_hash"].as_str()
                .ok_or_else(|| invalid("missing C import provided contract"))?;
            let effect = self.foreign_effect(contract)?;
            return CImport::resolve(&self.manifest, provider, foreign.symbol, effect, self.foreign_call_abi(contract)?, scope).map(Some);
        }
        function.get("c_import").map(|value| {
            CImport::from_value(&self.manifest, value, super::target_scope(function)?)
        }).transpose()
    }
}

pub fn is_c_import(function: &Value) -> bool {
    function["canonical_body"].get("foreign").is_some() || function.get("c_import").is_some()
}

pub(crate) fn foreign_symbol_key(body: &Value, legacy: Option<&Value>) -> Result<Option<(String, String)>> {
    if let Some(foreign) = foreign_body(body)? {
        return Ok(Some((foreign.import_hash, foreign.symbol)));
    }
    let Some(value) = legacy else { return Ok(None) };
    let import: CImport = serde_json::from_value(value.clone())?;
    if import.signature.is_some() || import.effect.is_some() {
        return Ok(None);
    }
    Ok(Some((import_hash(&serde_json::to_value(import.provider())?)?, import.symbol)))
}

/// An inline v15 import and an exact v17 reference can name the same implementation.
pub fn same_imported_function(left: &Value, right: &Value) -> Result<bool> {
    if !is_c_import(left) || !is_c_import(right)
        || ["impl_hash", "function_signature_hash", "provided_contract_hash", "arch", "os"]
            .iter().any(|&field| left[field] != right[field])
    {
        return Ok(false);
    }
    let pin = |row: &Value| foreign_symbol_key(&row["canonical_body"], row.get("c_import"));
    let Some(key) = pin(left)? else { return Ok(false) };
    Ok(pin(right)? == Some(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staged_shared_resolution_checks_the_linux_provider_and_call() {
        let manifest = Manifest {
            language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: String::new(),
            dependencies: Default::default(),
        };
        let linux = ("x86_64", "linux");
        let macos = ("aarch64", "macos");
        let resolve = |abi: &str, library: &str, symbol: &str, scope| {
            let provider = CImportProvider {
                abi: abi.into(), library: library.into(), linkage: CImportLinkage::StagedShared,
            };
            CImport::resolve(&manifest, provider, symbol.into(), None, None, scope)
        };
        let import = resolve(LINUX_X86_64_C_ABI, "support-v1.2", "work", linux).unwrap();
        assert_eq!(import.linkage, CImportLinkage::StagedShared);
        assert!(resolve(MACOS_AARCH64_C_ABI, "support", "work", macos).is_err());
        assert!(resolve(LINUX_X86_64_C_ABI, "support", "work", macos).is_err());
        assert!(resolve(LINUX_X86_64_C_ABI, "support", "bad-symbol", linux).is_err());
        for invalid in ["", "..", "lib/support", "support name"] {
            assert!(resolve(LINUX_X86_64_C_ABI, invalid, "work", linux).is_err());
        }
        assert!(CImport::resolve(
            &manifest, import.provider(), "work".into(), Some(CImportEffect::ReadPrefix), None, linux,
        ).is_err());
        assert!(CImport::resolve(
            &manifest, import.provider(), "work".into(), None, Some(CImportCallAbi::default()), linux,
        ).is_err());
        let older = Manifest { language_version: crate::SIMD_LANGUAGE_VERSION.into(), ..manifest };
        assert!(CImport::resolve(&older, import.provider(), "work".into(), None, None, linux).is_err());
    }
}
