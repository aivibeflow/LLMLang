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

/// Ordered parameter types and result of a nullable System V function pointer.
pub fn c_function_type<'a>(version: &str, spelling: &'a str) -> Option<(Vec<&'a str>, &'a str)> {
    if version != CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return None;
    }
    let contents = spelling.strip_prefix("CFunction<")?.strip_suffix('>')?;
    let abi_type = |name| c_scalar_type(name).is_some() || c_pointer_type(version, name).is_some();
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archive_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<CImportEffect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<CSignature>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CImportLinkage {
    StaticArchive,
    SystemLibrary,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CImportEffect {
    AcquireDescriptor,
    CloseDescriptor,
    ReadPrefix,
}

impl CImport {
    pub fn from_value(manifest: &Manifest, value: &Value, scope: (&str, &str)) -> Result<Self> {
        let import: Self = serde_json::from_value(value.clone())?;
        if manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION {
            return Err(invalid("C imports require the callable-effects edition"));
        }
        if !matches!((import.abi.as_str(), scope),
            (LINUX_X86_64_C_ABI, ("x86_64", "linux")) |
            (MACOS_AARCH64_C_ABI, ("aarch64", "macos")))
        {
            return Err(invalid("C imports require an admitted ABI and its exact function target"));
        }
        let mut bytes = import.symbol.bytes();
        if !bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
            || !bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            return Err(invalid("invalid C import symbol"));
        }
        match (import.linkage, import.archive_sha256.as_deref(), import.library.as_deref()) {
            (CImportLinkage::StaticArchive, Some(digest), None) => {
                super::check_hash(digest).map_err(|_| invalid("invalid C import archive SHA-256"))?;
            }
            (CImportLinkage::SystemLibrary, None, Some(library))
                if import.abi == MACOS_AARCH64_C_ABI && import.effect.is_none()
                    && !library.is_empty()
                    && library.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') => {}
            _ => return Err(invalid("C import requires a static archive digest or an admitted system library name")),
        }
        if import.effect.is_some() && import.abi != MACOS_AARCH64_C_ABI {
            return Err(invalid("C import effects require the macOS aarch64 C ABI"));
        }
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
            check_type(
                &parameter["type"],
                aliases.and_then(|aliases| aliases.parameters[index].alias()),
                true,
            )?;
        }
        let result = &signature.typed["result"];
        check_type(result, aliases.and_then(|aliases| aliases.result), false)?;
        let mutable_slices = parameters.iter()
            .filter(|parameter| c_byte_slice(&parameter["type"]) == Some(true)).count();
        let has_slice = parameters.iter().any(|parameter| c_byte_slice(&parameter["type"]).is_some());
        if (has_slice || self.effect.is_some()) && signature.typed["safety"] != "unsafe" {
            return Err(invalid("C imports with borrowed slices or native effects must be explicitly unsafe"));
        }
        let valid_effect = match self.effect {
            None => true,
            Some(CImportEffect::AcquireDescriptor) => result == "AbiResult",
            Some(CImportEffect::CloseDescriptor) => result == "AbiResult"
                && matches!(parameters.as_slice(), [fd] if fd["type"] == "I32"),
            Some(CImportEffect::ReadPrefix) => result == "AbiResult" && mutable_slices == 1,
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
        if export.abi != LINUX_X86_64_C_ABI {
            return Err(invalid("unsupported C export ABI"));
        }
        // The hosted artifact links a host runtime. Its symbols need a distinct namespace.
        if !export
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
        if let Some(signature) = &export.signature {
            signature.validate_parameter_names()?;
        }
        Ok(export)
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
