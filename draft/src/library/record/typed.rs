//! Typed SPG columns for the current repository profile.

use super::{invalid, wire, Column, Map, Result, Value};
use serde_json::json;

fn required(value: Option<&Value>) -> Result<&Value> {
    value.ok_or_else(|| invalid("missing typed column"))
}

fn object<'a>(value: Option<&'a Value>, allowed: &[&str]) -> Result<&'a Map<String, Value>> {
    let fields = required(value)?
        .as_object()
        .ok_or_else(|| invalid("expected object column"))?;
    if let Some(key) = fields.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(invalid(format!("unknown typed column {key}")));
    }
    Ok(fields)
}

macro_rules! message {
    ($wire:ident { $($field:ident => ($key:literal, $proto:literal, $required:literal)),+ $(,)? }) => {
        impl Column for wire::$wire {
            fn read(value: Option<&Value>) -> Result<Self> {
                let fields = object(value, &[$($key),+])?;
                Ok(Self {
                    $($field: {
                        let value = fields.get($key);
                        if $required && value.is_none() {
                            return Err(invalid(concat!("missing typed column ", $key)));
                        }
                        Column::read(value)?
                    }),+
                })
            }

            fn logical(&self) -> Result<Option<Value>> {
                let mut fields = Map::new();
                $(if let Some(value) = self.$field.logical()? {
                    fields.insert($key.into(), value);
                })+
                Ok(Some(Value::Object(fields)))
            }

            fn proto_json(&self) -> Option<Value> {
                let mut fields = Map::new();
                $(if let Some(value) = self.$field.proto_json() {
                    fields.insert($proto.into(), value);
                })+
                Some(Value::Object(fields))
            }
        }
    }
}

impl Column for u64 {
    fn read(value: Option<&Value>) -> Result<Self> {
        required(value)?
            .as_u64()
            .ok_or_else(|| invalid("expected unsigned integer column"))
    }

    fn logical(&self) -> Result<Option<Value>> {
        Ok(Some(json!(self)))
    }

    fn proto_json(&self) -> Option<Value> {
        Some(json!(self.to_string()))
    }
}

// The VERSIONS selection has no enclosing version stamp or import pins.
// All repeated fields reconstruct as arrays, including empty collections.
message!(SelectedStatic {
    name => ("name", "name", true),
    content_hash => ("content_hash", "contentHash", true),
});
message!(SelectedManifestRecord {
    profile => ("profile", "profile", true),
    implementations => ("implementations", "implementations", true),
    interfaces => ("interfaces", "interfaces", true),
    bindings => ("bindings", "bindings", true),
    structure_bindings => ("structure_bindings", "structureBindings", true),
    imports => ("imports", "imports", true),
    exports => ("exports", "exports", true),
    constants => ("constants", "constants", true),
    structures => ("structures", "structures", true),
    static_variables => ("static_variables", "staticVariables", true),
    contract_requests => ("contract_requests", "contractRequests", true),
    roots => ("roots", "roots", true),
});
message!(SelectedFunctionBinding {
    interface_hash => ("interface_hash", "interfaceHash", true),
    arch => ("arch", "arch", true),
    os => ("os", "os", true),
    impl_hash => ("impl_hash", "implHash", true),
});
message!(SelectedStructureBinding {
    structure_name => ("structure_name", "structureName", true),
    target_abi_profile => ("target_abi_profile", "targetAbiProfile", true),
    type_hash => ("type_hash", "typeHash", true),
});
message!(SelectedImport {
    library => ("library", "library", true),
    import_type => ("type", "type", true),
});
message!(SelectedExport {
    interface_hash => ("interface_hash", "interfaceHash", true),
    declaration => ("declaration", "declaration", true),
});
message!(SelectedContractRequest {
    contract_hash => ("contract_hash", "contractHash", true),
    user_request_texts => ("user_request_texts", "userRequestTexts", true),
});

impl Column for wire::SelectedRoot {
    fn read(value: Option<&Value>) -> Result<Self> {
        use crate::selected_manifest::SemanticRoot;
        use wire::selected_root::Role;
        let role = match serde_json::from_value(required(value)?.clone())? {
            SemanticRoot::EntryPoint { impl_hash } => Role::EntryPoint(impl_hash),
            SemanticRoot::StructureType { type_hash } => Role::StructureType(type_hash),
            SemanticRoot::StructureLayout { layout_hash } => Role::StructureLayout(layout_hash),
            SemanticRoot::Constant { constant_hash } => Role::Constant(constant_hash),
            SemanticRoot::ContractRequest { contract_hash } => Role::ContractRequest(contract_hash),
        };
        Ok(Self { role: Some(role) })
    }

    fn logical(&self) -> Result<Option<Value>> {
        use crate::selected_manifest::SemanticRoot;
        use wire::selected_root::Role;
        let root = match self.role.clone().ok_or_else(|| invalid("versions: missing root role"))? {
            Role::EntryPoint(impl_hash) => SemanticRoot::EntryPoint { impl_hash },
            Role::StructureType(type_hash) => SemanticRoot::StructureType { type_hash },
            Role::StructureLayout(layout_hash) => SemanticRoot::StructureLayout { layout_hash },
            Role::Constant(constant_hash) => SemanticRoot::Constant { constant_hash },
            Role::ContractRequest(contract_hash) => SemanticRoot::ContractRequest { contract_hash },
        };
        Ok(Some(serde_json::to_value(root)?))
    }

    fn proto_json(&self) -> Option<Value> {
        use wire::selected_root::Role;
        Some(match self.role.as_ref()? {
            Role::EntryPoint(hash) => json!({"entryPoint": hash}),
            Role::StructureType(hash) => json!({"structureType": hash}),
            Role::StructureLayout(hash) => json!({"structureLayout": hash}),
            Role::Constant(hash) => json!({"constant": hash}),
            Role::ContractRequest(hash) => json!({"contractRequest": hash}),
        })
    }
}

message!(CExportDeclaration {
    abi => ("abi", "abi", true),
    symbol => ("symbol", "symbol", true),
    signature => ("signature", "signature", false),
});
message!(CImportDeclaration {
    abi => ("abi", "abi", true),
    symbol => ("symbol", "symbol", true),
    linkage => ("linkage", "linkage", true),
    library => ("library", "library", true),
    effect => ("effect", "effect", false),
    signature => ("signature", "signature", false),
});
message!(CImportProvider {
    abi => ("abi", "abi", true),
    linkage => ("linkage", "linkage", true),
    library => ("library", "library", true),
});
message!(ForeignFunctionBody {
    import_hash => ("import_hash", "importHash", true),
    symbol => ("symbol", "symbol", true),
});

impl Column for wire::CanonicalFunctionBody {
    fn read(value: Option<&Value>) -> Result<Self> {
        use wire::canonical_function_body::Implementation;
        let value = required(value)?;
        let implementation = if let Some(source) = value.as_str() {
            Implementation::Source(source.into())
        } else {
            let fields = object(Some(value), &["foreign"])?;
            Implementation::Foreign(Column::read(fields.get("foreign"))?)
        };
        Ok(Self { implementation: Some(implementation) })
    }

    fn logical(&self) -> Result<Option<Value>> {
        use wire::canonical_function_body::Implementation;
        Ok(Some(match self.implementation.as_ref().ok_or_else(|| invalid("missing function implementation"))? {
            Implementation::Source(source) => json!(source),
            Implementation::Foreign(foreign) => json!({"foreign": foreign.logical()?}),
        }))
    }

    fn proto_json(&self) -> Option<Value> {
        use wire::canonical_function_body::Implementation;
        Some(match self.implementation.as_ref()? {
            Implementation::Source(source) => json!({"source": source}),
            Implementation::Foreign(foreign) => json!({"foreign": foreign.proto_json()?}),
        })
    }
}

message!(CSignatureDeclaration {
    parameters => ("parameters", "parameters", true),
    result => ("result", "result", true),
});

impl Column for wire::CTypeAliasSlot {
    fn read(value: Option<&Value>) -> Result<Self> {
        let value = required(value)?;
        if value.is_null() {
            return Ok(Self { r#type: None });
        }
        serde_json::from_value::<crate::c_abi::CTypeAlias>(value.clone())?;
        Ok(Self {
            r#type: Some(String::read(Some(value))?),
        })
    }

    fn logical(&self) -> Result<Option<Value>> {
        Ok(Some(json!(self.r#type)))
    }

    fn proto_json(&self) -> Option<Value> {
        Some(match &self.r#type {
            Some(alias) => json!({"type": alias}),
            None => json!({}),
        })
    }
}

impl Column for wire::CParameterSlot {
    fn read(value: Option<&Value>) -> Result<Self> {
        let value = required(value)?;
        if value.is_object() {
            let fields = object(Some(value), &["name", "alias"])?;
            let name = String::read(fields.get("name"))?;
            if !crate::c_abi::is_c_parameter_name(&name) {
                return Err(invalid(format!("invalid C parameter name {name:?}")));
            }
            let alias = fields
                .get("alias")
                .map(|alias| {
                    serde_json::from_value::<crate::c_abi::CTypeAlias>(alias.clone())?;
                    String::read(Some(alias))
                })
                .transpose()?;
            Ok(Self {
                r#type: alias,
                name: Some(name),
            })
        } else {
            let alias = wire::CTypeAliasSlot::read(Some(value))?.r#type;
            Ok(Self {
                r#type: alias,
                name: None,
            })
        }
    }

    fn logical(&self) -> Result<Option<Value>> {
        if self.name.is_some() {
            Ok(Some(self.with_type_field("alias")))
        } else {
            Ok(Some(json!(self.r#type)))
        }
    }

    fn proto_json(&self) -> Option<Value> {
        Some(self.with_type_field("type"))
    }
}

impl wire::CParameterSlot {
    fn with_type_field(&self, key: &str) -> Value {
        let mut fields = Map::new();
        if let Some(name) = &self.name {
            fields.insert("name".into(), json!(name));
        }
        if let Some(alias) = &self.r#type {
            fields.insert(key.into(), json!(alias));
        }
        Value::Object(fields)
    }
}

message!(ContractReview {
    decision => ("decision", "decision", true),
    reviewer => ("reviewer", "reviewer", false),
    key_identity => ("key_identity", "keyIdentity", false),
    signature => ("signature", "signature", false),
    version_hash => ("version_hash", "versionHash", false),
    packet_digest => ("packet_digest", "packetDigest", false),
    packet_bytes => ("packet_bytes", "packetBytes", false),
});
message!(StateSignature {
    roles => ("roles", "roles", true),
    compatibility => ("compatibility", "compatibility", false),
});
message!(StateRole {
    name => ("name", "name", true),
    shape => ("shape", "shape", true),
});
message!(StateView {
    fields => ("fields", "fields", true),
});
message!(StateField {
    path => ("path", "path", true),
    kind => ("type", "kind", true),
});

impl Column for wire::StateShape {
    fn read(value: Option<&Value>) -> Result<Self> {
        use wire::state_shape::Kind;
        let fields = object(value, &["fields", "struct_impl_hash"])?;
        let kind = match (fields.get("fields"), fields.get("struct_impl_hash")) {
            (Some(_), None) => Kind::View(wire::StateView::read(value)?),
            (None, Some(hash)) => Kind::StructImplHash(String::read(Some(hash))?),
            _ => return Err(invalid("expected exactly one state role shape")),
        };
        Ok(Self { kind: Some(kind) })
    }

    fn logical(&self) -> Result<Option<Value>> {
        use wire::state_shape::Kind;
        match self.kind.as_ref() {
            Some(Kind::View(view)) => view.logical(),
            Some(Kind::StructImplHash(hash)) => Ok(Some(json!({"struct_impl_hash": hash}))),
            None => Err(invalid("missing state role shape")),
        }
    }

    fn proto_json(&self) -> Option<Value> {
        use wire::state_shape::Kind;
        self.kind.as_ref().map(|kind| match kind {
            Kind::View(view) => json!({"view": view.proto_json()}),
            Kind::StructImplHash(hash) => json!({"structImplHash": hash}),
        })
    }
}

message!(StateObservation {
    role => ("role", "role", true),
    path => ("path", "path", true),
    state => ("state", "state", true),
});
message!(StateBinary {
    operator => ("operator", "operator", true),
    left => ("left", "left", true),
    right => ("right", "right", true),
});

fn tagged(value: &Value, op: &str, keys: &[&str]) -> Result<Value> {
    let fields = object(Some(value), keys)?;
    if fields.get("op").and_then(Value::as_str) != Some(op) {
        return Err(invalid("unexpected state predicate operation"));
    }
    let mut fields = fields.clone();
    fields.remove("op");
    Ok(Value::Object(fields))
}

impl Column for wire::StatePredicate {
    fn read(value: Option<&Value>) -> Result<Self> {
        use wire::state_predicate::Kind;
        let value = required(value)?;
        let kind = match value["op"].as_str() {
            Some("bool") => Kind::Boolean(
                tagged(value, "bool", &["op", "value"])?["value"]
                    .as_bool()
                    .ok_or_else(|| invalid("expected boolean state predicate"))?,
            ),
            Some("int") => Kind::Integer(
                tagged(value, "int", &["op", "value"])?["value"]
                    .as_i64()
                    .ok_or_else(|| invalid("expected integer state predicate"))?,
            ),
            Some("field") => Kind::Field(wire::StateObservation::read(Some(&tagged(
                value,
                "field",
                &["op", "role", "path", "state"],
            )?))?),
            Some("not") => {
                let fields = tagged(value, "not", &["op", "operand"])?;
                Kind::Negate(Box::new(Self::read(fields.get("operand"))?))
            }
            Some("binary") => {
                let fields = tagged(value, "binary", &["op", "operator", "left", "right"])?;
                Kind::Binary(Box::new(wire::StateBinary::read(Some(&fields))?))
            }
            _ => return Err(invalid("unknown state predicate operation")),
        };
        Ok(Self { kind: Some(kind) })
    }

    fn logical(&self) -> Result<Option<Value>> {
        use wire::state_predicate::Kind;
        let (op, mut value) = match self.kind.as_ref() {
            Some(Kind::Boolean(value)) => ("bool", json!({"value": value})),
            Some(Kind::Integer(value)) => ("int", json!({"value": value})),
            Some(Kind::Field(field)) => ("field", required(field.logical()?.as_ref())?.clone()),
            Some(Kind::Negate(operand)) => ("not", json!({"operand": operand.logical()?})),
            Some(Kind::Binary(binary)) => ("binary", required(binary.logical()?.as_ref())?.clone()),
            None => return Err(invalid("missing state predicate kind")),
        };
        value["op"] = json!(op);
        Ok(Some(value))
    }

    fn proto_json(&self) -> Option<Value> {
        use wire::state_predicate::Kind;
        self.kind.as_ref().map(|kind| match kind {
            Kind::Boolean(value) => json!({"boolean": value}),
            Kind::Integer(value) => json!({"integer": value.to_string()}),
            Kind::Field(field) => json!({"field": field.proto_json()}),
            Kind::Negate(operand) => json!({"negate": operand.proto_json()}),
            Kind::Binary(binary) => json!({"binary": binary.proto_json()}),
        })
    }
}

impl<T: Column> Column for Box<T> {
    fn read(value: Option<&Value>) -> Result<Self> {
        Ok(Box::new(T::read(value)?))
    }

    fn logical(&self) -> Result<Option<Value>> {
        self.as_ref().logical()
    }

    fn proto_json(&self) -> Option<Value> {
        self.as_ref().proto_json()
    }
}

message!(ConversionCheck {
    binding => ("binding", "binding", true),
    level => ("level", "level", true),
});
message!(ProcessCase {
    id => ("id", "id", true),
    requirements => ("requirements", "requirements", true),
    args => ("args", "args", true),
    stdin => ("stdin", "stdin", true),
    stdout_sink => ("stdout_sink", "stdoutSink", true),
    stdout => ("stdout", "stdout", false),
    stderr => ("stderr", "stderr", false),
    exit => ("exit", "exit", true),
});

impl Column for wire::ProcessOutput {
    fn read(value: Option<&Value>) -> Result<Self> {
        let value = required(value)?;
        let hex_bytes = if value.is_null() {
            None
        } else {
            Some(String::read(Some(value))?)
        };
        Ok(Self { hex_bytes })
    }

    fn logical(&self) -> Result<Option<Value>> {
        Ok(Some(json!(self.hex_bytes)))
    }

    fn proto_json(&self) -> Option<Value> {
        Some(match &self.hex_bytes {
            Some(bytes) => json!({"hexBytes": bytes}),
            None => json!({}),
        })
    }
}

impl Column for wire::ProcessExit {
    fn read(value: Option<&Value>) -> Result<Self> {
        use wire::process_exit::Kind;
        let value = required(value)?;
        let kind = if value.as_str() == Some("nonzero") {
            Kind::Nonzero(true)
        } else if let Some(code) = value.as_u64().and_then(|code| u8::try_from(code).ok()) {
            Kind::Code(code.into())
        } else {
            return Err(invalid("invalid process exit expectation"));
        };
        Ok(Self { kind: Some(kind) })
    }

    fn logical(&self) -> Result<Option<Value>> {
        use wire::process_exit::Kind;
        Ok(Some(match self.kind {
            Some(Kind::Code(value)) if value <= u8::MAX.into() => json!(value),
            Some(Kind::Nonzero(true)) => json!("nonzero"),
            _ => return Err(invalid("invalid process exit expectation")),
        }))
    }

    fn proto_json(&self) -> Option<Value> {
        use wire::process_exit::Kind;
        self.kind.as_ref().map(|kind| match kind {
            Kind::Code(code) => json!({"code": code}),
            Kind::Nonzero(nonzero) => json!({"nonzero": nonzero}),
        })
    }
}

const COROUTINE_SWITCH: u32 = 1 << 1;
const COROUTINE_WAIT: u32 = 1 << 2;
const THREAD_SWITCH: u32 = 1 << 3;
const THREAD_BLOCK: u32 = 1 << 4;
const KNOWN_SCHEDULING_EFFECTS: u32 = (1 << 5) - 1;

/// Normalized ADR-070 evidence for checked invocation paths.
///
/// Other bits are proven absent at the modeled boundary. An explicit empty
/// summary uses two zero masks. A caller with no evidence leaves all bits unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SchedulingEffectEvidence {
    known_may_mask: u32,
    unknown_mask: u32,
}

/// The result of checking a request to exclude effects at a verified boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchedulingExclusionCheck {
    Satisfied,
    /// Known conflicting bits in the expanded exclusion.
    Disallowed(u32),
    /// Bits in the expanded exclusion whose absence is unproven.
    Unresolved(u32),
}

impl SchedulingEffectEvidence {
    pub(crate) const UNRESOLVED: Self = Self {
        known_may_mask: 0,
        unknown_mask: KNOWN_SCHEDULING_EFFECTS,
    };

    pub(crate) const POTENTIAL_COROUTINE_WAIT: Self = Self {
        known_may_mask: COROUTINE_WAIT | COROUTINE_SWITCH,
        unknown_mask: 0,
    };

    /// Build evidence from known possible effects and unresolved effects.
    pub fn from_masks(known_may_mask: u32, unknown_mask: u32) -> Result<Self> {
        Self { known_may_mask, unknown_mask }.normalized()
    }

    /// Union effects from reachable paths on the same invocation boundary.
    pub fn merge(self, other: Self) -> Self {
        let known_may_mask = self.known_may_mask | other.known_may_mask;
        let unknown_mask = (self.unknown_mask | other.unknown_mask) & !known_may_mask;
        Self { known_may_mask, unknown_mask }
    }

    /// Check the policy closure of an explicit ADR-070 exclusion.
    ///
    /// Report a known conflict first if the exclusion also intersects unknown bits.
    pub fn check_exclusions(self, requested: u32) -> Result<SchedulingExclusionCheck> {
        self.check_allowed_mask(Self::allowed_after_exclusions(requested)?)
    }

    pub(crate) fn allowed_after_exclusions(requested: u32) -> Result<u32> {
        if requested & !KNOWN_SCHEDULING_EFFECTS != 0 {
            return Err(invalid("unknown bit in scheduling effect exclusion mask"));
        }

        let mut excluded = requested;
        if requested & COROUTINE_SWITCH != 0 {
            excluded |= COROUTINE_WAIT | THREAD_SWITCH | THREAD_BLOCK;
        }
        if requested & THREAD_SWITCH != 0 {
            excluded |= THREAD_BLOCK;
        }

        Ok(KNOWN_SCHEDULING_EFFECTS & !excluded)
    }

    /// The exact normalized may and unresolved sets, respectively.
    pub fn masks(self) -> (u32, u32) {
        (self.known_may_mask, self.unknown_mask)
    }

    /// Compare with a canonical upper bound. Its complement is already
    /// expanded and must not be interpreted as a list of policy shorthands.
    pub fn check_allowed_mask(self, allowed: u32) -> Result<SchedulingExclusionCheck> {
        let bound = wire::SchedulingEffectBound { allowed_mask: Some(allowed) };
        self.check_absent(KNOWN_SCHEDULING_EFFECTS & !bound.checked_mask()?)
    }

    fn check_absent(self, excluded: u32) -> Result<SchedulingExclusionCheck> {
        let known_conflicts = self.known_may_mask & excluded;
        let unresolved = self.unknown_mask & excluded;
        if known_conflicts != 0 {
            Ok(SchedulingExclusionCheck::Disallowed(known_conflicts))
        } else if unresolved != 0 {
            Ok(SchedulingExclusionCheck::Unresolved(unresolved))
        } else {
            Ok(SchedulingExclusionCheck::Satisfied)
        }
    }

    fn normalized(self) -> Result<Self> {
        let with_implications = |mask| {
            if mask & COROUTINE_WAIT != 0 {
                mask | COROUTINE_SWITCH
            } else {
                mask
            }
        };
        if (self.known_may_mask | self.unknown_mask) & !KNOWN_SCHEDULING_EFFECTS != 0 {
            return Err(invalid("unknown bit in scheduling effect mask"));
        }
        let known_may_mask = with_implications(self.known_may_mask);
        // Possible waiting makes switching unresolved until it is established.
        // A positive fact takes precedence over unresolved evidence for its bit.
        let unknown_mask = with_implications(self.unknown_mask) & !known_may_mask;
        Ok(Self { known_may_mask, unknown_mask })
    }
}

impl wire::SchedulingEffectBound {
    fn checked_mask(&self) -> Result<u32> {
        let mask = self.allowed_mask.ok_or_else(|| invalid("missing scheduling effect mask"))?;
        let normalized = SchedulingEffectEvidence::from_masks(mask, 0)?;
        if normalized.known_may_mask != mask {
            return Err(invalid("coroutine_wait requires coroutine_switch in scheduling effect mask"));
        }
        Ok(mask)
    }
}

impl Column for wire::SchedulingEffectBound {
    fn read(value: Option<&Value>) -> Result<Self> {
        let fields = object(value, &["allowed_mask"])?;
        let allowed_mask = fields.get("allowed_mask").map(|value| {
            value.as_u64().and_then(|value| u32::try_from(value).ok())
                .ok_or_else(|| invalid("expected an unsigned 32-bit scheduling effect mask"))
        }).transpose()?;
        let bound = Self { allowed_mask };
        bound.checked_mask()?;
        Ok(bound)
    }

    fn logical(&self) -> Result<Option<Value>> {
        Ok(Some(json!({"allowed_mask": self.checked_mask()?})))
    }

    fn proto_json(&self) -> Option<Value> {
        self.allowed_mask.map(|mask| json!({"allowedMask": mask}))
    }
}

impl Column for wire::CImportCallAbi {
    fn read(value: Option<&Value>) -> Result<Self> {
        let mut abi = None;
        crate::c_abi::read_call_abi(&mut abi, required(value)?)?;
        let abi = abi.expect("parsed ABI");
        let index = |value| u32::try_from(value).map_err(|_| invalid("foreign ABI parameter index is too large"));
        Ok(Self {
            variadic_after: abi.variadic_after.map(index).transpose()?,
            pointer_only: abi.pointer_only.into_iter().map(index).collect::<Result<_>>()?,
        })
    }

    fn logical(&self) -> Result<Option<Value>> {
        let mut value = serde_json::Map::new();
        if let Some(after) = self.variadic_after {
            value.insert("variadic_after".into(), json!(after));
        }
        if !self.pointer_only.is_empty() {
            value.insert("pointer_only".into(), json!(self.pointer_only));
        }
        Ok(Some(Value::Object(value)))
    }

    fn proto_json(&self) -> Option<Value> {
        let mut value = serde_json::Map::new();
        if let Some(after) = self.variadic_after {
            value.insert("variadicAfter".into(), json!(after));
        }
        if !self.pointer_only.is_empty() {
            value.insert("pointerOnly".into(), json!(self.pointer_only));
        }
        Some(Value::Object(value))
    }
}

mod outcome_wire;
pub use outcome_wire::StagedFunctionRule;

impl Column for wire::RulePredicate {
    fn read(value: Option<&Value>) -> Result<Self> {
        use wire::rule_predicate::Kind;
        let value = required(value)?;
        let kind = match value {
            Value::Bool(value) => Kind::Boolean(*value),
            Value::String(value) => Kind::Expression(value.clone()),
            Value::Object(fields) if fields.contains_key("scheduling_effects") => {
                let fields = object(Some(value), &["scheduling_effects"])?;
                Kind::SchedulingEffects(wire::SchedulingEffectBound::read(fields.get("scheduling_effects"))?)
            }
            Value::Object(fields) if fields.contains_key("syscall_boundary") => {
                let fields = object(Some(value), &["syscall_boundary"])?;
                Kind::SyscallBoundary(wire::SyscallBoundary::read(fields.get("syscall_boundary"))?)
            }
            Value::Object(fields) if fields.contains_key("op") => {
                Kind::State(wire::StatePredicate::read(Some(value))?)
            }
            Value::Object(fields) if fields.contains_key("expect") => {
                Kind::FunctionCase(wire::FunctionCase::from_predicate(value)?)
            }
            Value::Object(fields) if fields.contains_key("id") => {
                Kind::Process(wire::ProcessCase::read(Some(value))?)
            }
            Value::Object(fields) if fields.contains_key("variadic_after") || fields.contains_key("pointer_only") => {
                Kind::ForeignAbi(wire::CImportCallAbi::read(Some(value))?)
            }
            Value::Object(fields) if fields.contains_key("binding") => {
                Kind::Conversion(wire::ConversionCheck::read(Some(value))?)
            }
            _ => return Err(invalid("unknown typed contract predicate")),
        };
        Ok(Self { kind: Some(kind) })
    }

    fn logical(&self) -> Result<Option<Value>> {
        use wire::rule_predicate::Kind;
        match self.kind.as_ref() {
            Some(Kind::Boolean(value)) => Ok(Some(json!(value))),
            Some(Kind::Expression(value)) => Ok(Some(json!(value))),
            Some(Kind::State(state)) => state.logical(),
            Some(Kind::FunctionCase(case)) => Ok(Some(case.predicate()?)),
            Some(Kind::Process(process)) => process.logical(),
            Some(Kind::Conversion(conversion)) => conversion.logical(),
            Some(Kind::ForeignAbi(abi)) => abi.logical(),
            Some(Kind::SyscallBoundary(boundary)) => Ok(Some(json!({
                "syscall_boundary": boundary.logical()?,
            }))),
            Some(Kind::SchedulingEffects(bound)) => {
                Ok(Some(json!({"scheduling_effects": bound.logical()?})))
            }
            Some(Kind::OutcomeEffect(_)) => Err(invalid("outcome_effect has no registered wire profile")),
            None => Err(invalid("missing typed contract predicate")),
        }
    }

    fn proto_json(&self) -> Option<Value> {
        use wire::rule_predicate::Kind;
        let kind = self.kind.as_ref()?;
        Some(match kind {
            Kind::OutcomeEffect(_) => return None, // Rejected by logical() before projection.
            Kind::Boolean(value) => json!({"boolean": value}),
            Kind::Expression(value) => json!({"expression": value}),
            Kind::State(state) => json!({"state": state.proto_json()}),
            Kind::FunctionCase(case) => json!({"functionCase": case.proto_json()?}),
            Kind::Process(process) => json!({"process": process.proto_json()}),
            Kind::Conversion(conversion) => json!({"conversion": conversion.proto_json()}),
            Kind::ForeignAbi(abi) => json!({"foreignAbi": abi.proto_json()}),
            Kind::SyscallBoundary(boundary) => json!({"syscallBoundary": boundary.proto_json()}),
            Kind::SchedulingEffects(bound) => json!({"schedulingEffects": bound.proto_json()}),
        })
    }
}

impl Column for wire::SyscallBoundary {
    fn read(value: Option<&Value>) -> Result<Self> {
        use wire::syscall_entry::State;
        let mut value = required(value)?.clone();
        let mut entry = value
            .as_object_mut()
            .and_then(|fields| fields.remove("entry"))
            .ok_or_else(|| invalid("missing syscall entry"))?;
        let fields = entry
            .as_object_mut()
            .ok_or_else(|| invalid("invalid syscall entry"))?;
        let state = fields.remove("state");
        let state = match state.as_ref().and_then(Value::as_str) {
            Some("recorded") => {
                if let Some(outcome) = entry.get_mut("outcome").and_then(Value::as_object_mut) {
                    if outcome.get("mode").is_some_and(Value::is_object) {
                        let mode = outcome.remove("mode").expect("present mode");
                        if outcome.insert("continuation".into(), mode).is_some() {
                            return Err(invalid("duplicate syscall continuation"));
                        }
                    }
                }
                State::Recorded(serde_json::from_value(entry)?)
            }
            Some("revoked") => State::Revoked(serde_json::from_value(entry)?),
            _ => return Err(invalid("invalid syscall entry state")),
        };
        let mut boundary: Self = serde_json::from_value(value)?;
        crate::check_hash(&boundary.implementation_hash)?;
        boundary.entry = Some(wire::SyscallEntry { state: Some(state) });
        Ok(boundary)
    }

    fn logical(&self) -> Result<Option<Value>> {
        let mut value = serde_json::to_value(self)?;
        let (state, mut entry) = self.entry_fields()?;
        if let Some(outcome) = entry.get_mut("outcome").and_then(Value::as_object_mut) {
            if let Some(mode) = outcome.remove("continuation") {
                if outcome.insert("mode".into(), mode).is_some() {
                    return Err(invalid("duplicate syscall continuation"));
                }
            }
        }
        entry["state"] = json!(state);
        value["entry"] = entry;
        Ok(Some(value))
    }

    fn proto_json(&self) -> Option<Value> {
        let mut value = serde_json::to_value(self).expect("serializable syscall boundary");
        let (state, entry) = self.entry_fields().expect("validated syscall boundary");
        value["entry"] = json!({(state): entry});
        Some(syscall_proto_json(value))
    }
}

impl wire::SyscallBoundary {
    fn entry_fields(&self) -> Result<(&'static str, Value)> {
        use wire::syscall_entry::State;
        match self.entry.as_ref().and_then(|entry| entry.state.as_ref()) {
            Some(State::Recorded(entry)) => Ok(("recorded", serde_json::to_value(entry)?)),
            Some(State::Revoked(entry)) => Ok(("revoked", serde_json::to_value(entry)?)),
            None => Err(invalid("missing syscall entry state")),
        }
    }
}

fn syscall_proto_json(value: Value) -> Value {
    match value {
        Value::Array(rows) => Value::Array(rows.into_iter().map(syscall_proto_json).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .filter_map(|(key, value)| {
                    if value.is_null()
                        || value.as_array().is_some_and(Vec::is_empty)
                        || value.as_object().is_some_and(Map::is_empty)
                        || (key == "number" && value == 0)
                    {
                        return None;
                    }
                    let mut segments = key.split('_');
                    let mut name = segments.next().unwrap_or_default().to_owned();
                    for segment in segments {
                        let mut chars = segment.chars();
                        name.extend(chars.next().map(|ch| ch.to_ascii_uppercase()));
                        name.extend(chars);
                    }
                    let value = match key.as_str() {
                        "min_success" | "max_success" => json!(value.to_string()),
                        "commands" | "legacy_builtin_implementations" => value,
                        _ => syscall_proto_json(value),
                    };
                    Some((name, value))
                })
                .collect(),
        ),
        other => other,
    }
}

message!(StructureDeclaration {
    name => ("name", "name", true),
    fields => ("fields", "fields", true),
    parents => ("parents", "parents", true),
    copy_policy => ("copy_policy", "copyPolicy", true),
    contract_hash => ("contract_hash", "contractHash", false),
    cleanup => ("cleanup", "cleanup", false),
    resource => ("resource", "resource", false),
    variants => ("variants", "variants", false),
});
message!(StructureField {
    name => ("name", "name", true),
    kind => ("type", "kind", true),
});
message!(ParentSubobject {
    name => ("name", "name", true),
    struct_impl_hash => ("struct_impl_hash", "structImplHash", true),
});
message!(StructureResource {
    field => ("field", "field", true),
    profile => ("profile", "profile", true),
});
message!(StructureVariant {
    name => ("name", "name", true),
    payload => ("payload", "payload", true),
});

impl Column for wire::StructureVariants {
    fn read(value: Option<&Value>) -> Result<Self> {
        Ok(Self {
            variants: Vec::read(value)?,
        })
    }

    fn logical(&self) -> Result<Option<Value>> {
        self.variants.logical()
    }

    fn proto_json(&self) -> Option<Value> {
        Some(
            self.variants
                .proto_json()
                .map_or_else(|| json!({}), |rows| json!({"variants": rows})),
        )
    }
}

message!(FixedScalarArray {
    element => ("element", "element", true),
    length => ("length", "length", true),
});

fn fixed_array_column(value: &Value) -> Result<wire::FixedScalarArray> {
    let array: crate::structure::FixedScalarArray = serde_json::from_value(value.clone())?;
    array.c_geometry()?;
    wire::FixedScalarArray::read(Some(value))
}

impl Column for wire::MemberType {
    fn read(value: Option<&Value>) -> Result<Self> {
        use wire::member_type::Kind;
        let value = required(value)?;
        let kind = match value {
            Value::String(kind) => Kind::Scalar(kind.clone()),
            Value::Array(_) => Kind::VariantPayload(wire::VariantPayload {
                types: Vec::read(Some(value))?,
            }),
            Value::Object(fields) if fields.len() == 1 => {
                let (key, value) = fields.iter().next().expect("one field");
                if key == "fixed_array" {
                    return Ok(Self { kind: Some(Kind::FixedArray(fixed_array_column(value)?)) });
                }
                let hash = String::read(Some(value))?;
                crate::check_hash(&hash)?;
                match key.as_str() {
                    "struct_impl_hash" => Kind::StructImplHash(hash),
                    "type_hash" => Kind::TypeHash(hash),
                    "constant_hash" => Kind::ConstantHash(hash),
                    _ => return Err(invalid("unknown structured member type")),
                }
            }
            _ => return Err(invalid("invalid structured member type")),
        };
        Ok(Self { kind: Some(kind) })
    }

    fn logical(&self) -> Result<Option<Value>> {
        use wire::member_type::Kind;
        Ok(Some(match self.kind.as_ref() {
            Some(Kind::Scalar(kind)) => json!(kind),
            Some(Kind::StructImplHash(hash)) => json!({"struct_impl_hash": hash}),
            Some(Kind::TypeHash(hash)) => json!({"type_hash": hash}),
            Some(Kind::ConstantHash(hash)) => json!({"constant_hash": hash}),
            Some(Kind::VariantPayload(payload)) => json!(payload.types),
            Some(Kind::FixedArray(array)) => {
                let logical = required(array.logical()?.as_ref())?.clone();
                fixed_array_column(&logical)?;
                json!({"fixed_array": logical})
            }
            None => return Err(invalid("missing structured member type")),
        }))
    }

    fn proto_json(&self) -> Option<Value> {
        use wire::member_type::Kind;
        self.kind.as_ref().map(|kind| match kind {
            Kind::Scalar(kind) => json!({"scalar": kind}),
            Kind::StructImplHash(hash) => json!({"structImplHash": hash}),
            Kind::TypeHash(hash) => json!({"typeHash": hash}),
            Kind::ConstantHash(hash) => json!({"constantHash": hash}),
            Kind::FixedArray(array) => json!({"fixedArray": array.proto_json()}),
            Kind::VariantPayload(payload) => match payload.types.proto_json() {
                Some(types) => json!({"variantPayload": {"types": types}}),
                None => json!({"variantPayload": {}}),
            },
        })
    }
}

message!(TargetAbiProfile {
    abi => ("abi", "abi", true),
    version => ("version", "version", true),
});
message!(LayoutDescriptor {
    field_offsets => ("field_offsets", "fieldOffsets", true),
    size => ("size", "size", true),
    alignment => ("alignment", "alignment", true),
    internal_padding => ("internal_padding", "internalPadding", true),
    trailing_padding => ("trailing_padding", "trailingPadding", true),
    array_stride => ("array_stride", "arrayStride", true),
});
message!(LayoutPadding {
    offset => ("offset", "offset", true),
    size => ("size", "size", true),
});

message!(ExactLayoutDescriptor {
    field_offsets => ("field_offsets", "fieldOffsets", true),
    size => ("size", "size", true),
    alignment => ("alignment", "alignment", true),
    internal_padding => ("internal_padding", "internalPadding", true),
    trailing_padding => ("trailing_padding", "trailingPadding", true),
    array_stride => ("array_stride", "arrayStride", true),
    fields => ("fields", "fields", false),
});

impl Column for wire::LayoutFieldOptions {
    fn read(value: Option<&Value>) -> Result<Self> {
        let fields = object(value, &["byte_order", "layout_hash"])?;
        let byte_order = fields.get("byte_order").map(|value| {
            use wire::FixedByteOrder::*;
            match value.as_str() {
                Some("le") => Ok(Le as i32),
                Some("be") => Ok(Be as i32),
                Some("net") => Ok(Net as i32),
                _ => Err(invalid("expected a canonical fixed field byte order")),
            }
        }).transpose()?;
        let layout_hash = fields.get("layout_hash").map(|value| {
            let hash = String::read(Some(value))?;
            crate::check_hash(&hash)?;
            Ok::<_, crate::Error>(hash)
        }).transpose()?;
        if byte_order.is_none() && layout_hash.is_none() {
            return Err(invalid("omit empty field layout options"));
        }
        Ok(Self { byte_order, layout_hash })
    }

    fn logical(&self) -> Result<Option<Value>> {
        let mut fields = Map::new();
        if let Some(value) = self.byte_order {
            let kind = wire::FixedByteOrder::try_from(value)
                .ok()
                .filter(|kind| *kind as i32 != 0)
                .ok_or_else(|| invalid("unknown fixed field byte order"))?;
            fields.insert("byte_order".into(), json!(kind.as_str_name().to_ascii_lowercase()));
        }
        if let Some(hash) = &self.layout_hash {
            fields.insert("layout_hash".into(), json!(hash));
        }
        Ok(Some(Value::Object(fields)))
    }

    fn proto_json(&self) -> Option<Value> {
        let mut fields = Map::new();
        if let Some(kind) = self.byte_order.and_then(|number| wire::FixedByteOrder::try_from(number).ok()) {
            fields.insert("byteOrder".into(), json!(kind.as_str_name()));
        }
        if let Some(hash) = &self.layout_hash {
            fields.insert("layoutHash".into(), json!(hash));
        }
        Some(Value::Object(fields))
    }
}

impl Column for std::collections::BTreeMap<String, wire::LayoutFieldOptions> {
    fn read(value: Option<&Value>) -> Result<Self> {
        let Some(value) = value else { return Ok(Self::new()); };
        let fields = value.as_object()
            .filter(|fields| !fields.is_empty())
            .ok_or_else(|| invalid("omit an empty layout field map"))?;
        fields.iter().map(|(name, value)| {
            if !crate::structure::identifier(name) {
                return Err(invalid(format!("invalid layout field name {name}")));
            }
            Ok((name.clone(), wire::LayoutFieldOptions::read(Some(value))?))
        }).collect()
    }

    fn logical(&self) -> Result<Option<Value>> {
        if self.is_empty() {
            return Ok(None);
        }
        let fields = self.iter().map(|(name, options)| {
            Ok((name.clone(), options.logical()?.expect("field options are present")))
        }).collect::<Result<Map<_, _>>>()?;
        Ok(Some(Value::Object(fields)))
    }

    fn proto_json(&self) -> Option<Value> {
        (!self.is_empty()).then(|| Value::Object(self.iter().filter_map(|(name, options)| {
            options.proto_json().map(|options| (name.clone(), options))
        }).collect()))
    }
}

impl Column for wire::VerificationCertificate {
    fn read(value: Option<&Value>) -> Result<Self> {
        let certificate: crate::VerificationCertificate =
            serde_json::from_value(required(value)?.clone())?;
        let (format, payload) = certificate.into_parts();
        Ok(Self { format: Some(format), payload: Some(payload) })
    }

    fn logical(&self) -> Result<Option<Value>> {
        let format = self.format.as_deref().ok_or_else(|| invalid("missing certificate format"))?;
        let payload = self.payload.as_deref().ok_or_else(|| invalid("missing certificate payload"))?;
        let certificate = crate::VerificationCertificate::from_bytes(format, payload)?;
        Ok(Some(serde_json::to_value(certificate)?))
    }

    fn proto_json(&self) -> Option<Value> {
        self.logical().ok().flatten()
    }
}

#[cfg(test)]
mod scheduling_evidence_tests {
    use super::*;

    #[test]
    fn staged_evidence_closes_wait_without_inventing_other_effects() {
        let kernel_entry = 1 << 0;
        let thread_switch = 1 << 3;
        let thread_block = 1 << 4;
        for (label, reported, implied) in [
            ("raw Linux syscall", kernel_entry, kernel_entry),
            ("ready yield", COROUTINE_SWITCH, COROUTINE_SWITCH),
            ("pending completion wait", COROUTINE_WAIT, COROUTINE_WAIT | COROUTINE_SWITCH),
            ("Linux sched_yield", kernel_entry | thread_switch, kernel_entry | thread_switch),
            ("OS thread join", thread_block, thread_block),
        ] {
            let evidence = SchedulingEffectEvidence {
                known_may_mask: reported,
                unknown_mask: KNOWN_SCHEDULING_EFFECTS & !reported,
            }.normalized().unwrap();
            assert_eq!(evidence.known_may_mask, implied, "{label}");
            assert_eq!(evidence.unknown_mask, KNOWN_SCHEDULING_EFFECTS & !implied, "{label}");
        }
    }

    #[test]
    fn scheduling_effect_canonical_bound_is_subset_not_exclusion_closure() {
        use SchedulingExclusionCheck::*;
        for allowed in 0..=32 {
            for known in 0..=31 {
                let evidence = SchedulingEffectEvidence::from_masks(known, 0).unwrap();
                let check = evidence.check_allowed_mask(allowed);
                if allowed == 32 || allowed & COROUTINE_WAIT != 0 && allowed & COROUTINE_SWITCH == 0 {
                    assert!(check.is_err());
                    continue;
                }
                let conflict = evidence.masks().0 & !allowed;
                assert_eq!(check.unwrap(), if conflict == 0 { Satisfied } else { Disallowed(conflict) });
                let unknown = SchedulingEffectEvidence::from_masks(0, known).unwrap();
                assert_eq!(unknown.check_allowed_mask(allowed).unwrap(),
                    if conflict == 0 { Satisfied } else { Unresolved(conflict) });
            }
        }
    }

    #[test]
    fn exclusions_check_known_unknown_and_absent_evidence_for_each_effect() {
        use SchedulingExclusionCheck::{Disallowed, Satisfied, Unresolved};

        let known = SchedulingEffectEvidence::from_masks(KNOWN_SCHEDULING_EFFECTS, 0).unwrap();
        let unknown = SchedulingEffectEvidence::from_masks(0, KNOWN_SCHEDULING_EFFECTS).unwrap();
        let empty = SchedulingEffectEvidence::from_masks(0, 0).unwrap();
        for (requested, expanded) in [
            (1, 1),
            (COROUTINE_SWITCH, COROUTINE_SWITCH | COROUTINE_WAIT | THREAD_SWITCH | THREAD_BLOCK),
            (COROUTINE_WAIT, COROUTINE_WAIT),
            (THREAD_SWITCH, THREAD_SWITCH | THREAD_BLOCK),
            (THREAD_BLOCK, THREAD_BLOCK),
        ] {
            assert_eq!(known.check_exclusions(requested).unwrap(), Disallowed(expanded));
            assert_eq!(unknown.check_exclusions(requested).unwrap(), Unresolved(expanded));
            assert_eq!(empty.check_exclusions(requested).unwrap(), Satisfied);
            let unrelated = SchedulingEffectEvidence::from_masks(0, KNOWN_SCHEDULING_EFFECTS & !expanded).unwrap();
            assert_eq!(unrelated.check_exclusions(requested).unwrap(), Satisfied);
            let checked_callee = SchedulingEffectEvidence::from_masks(requested, 0).unwrap();
            assert_eq!(checked_callee.merge(unknown).check_exclusions(requested).unwrap(), Disallowed(requested));
        }
        assert_eq!(unknown.check_exclusions(0).unwrap(), Satisfied);
        assert!(empty.check_exclusions(1 << 5).is_err());
    }

    #[test]
    fn merging_exact_callees_keeps_wait_implication_and_unresolved_thread_effects() {
        use SchedulingExclusionCheck::{Disallowed, Unresolved};

        let waiting = SchedulingEffectEvidence::from_masks(COROUTINE_WAIT, THREAD_SWITCH).unwrap();
        let syscall = SchedulingEffectEvidence::from_masks(1, THREAD_BLOCK).unwrap();
        let merged = waiting.merge(syscall);
        assert_eq!(merged, syscall.merge(waiting));
        assert_eq!(merged.known_may_mask, 1 | COROUTINE_WAIT | COROUTINE_SWITCH);
        assert_eq!(merged.unknown_mask, THREAD_SWITCH | THREAD_BLOCK);
        assert_eq!(merged.check_exclusions(COROUTINE_SWITCH).unwrap(), Disallowed(COROUTINE_SWITCH | COROUTINE_WAIT));
        assert_eq!(merged.check_exclusions(THREAD_SWITCH).unwrap(), Unresolved(THREAD_SWITCH | THREAD_BLOCK));
    }

    #[test]
    fn unresolved_wait_keeps_switch_unresolved_and_zero_stays_distinct() {
        let partial = SchedulingEffectEvidence {
            known_may_mask: 0,
            unknown_mask: COROUTINE_WAIT,
        }.normalized().unwrap();
        assert_eq!(partial.known_may_mask, 0);
        assert_eq!(partial.unknown_mask, COROUTINE_WAIT | COROUTINE_SWITCH);

        let empty = SchedulingEffectEvidence { known_may_mask: 0, unknown_mask: 0 }.normalized().unwrap();
        let unknown = SchedulingEffectEvidence {
            known_may_mask: 0,
            unknown_mask: KNOWN_SCHEDULING_EFFECTS,
        }.normalized().unwrap();
        assert_ne!(empty, unknown);
        assert!(SchedulingEffectEvidence {
            known_may_mask: 0, unknown_mask: 1 << 5,
        }.normalized().is_err());
    }
}

#[cfg(test)]
mod fixed_array_wire_tests {
    use super::*;
    use prost::Message;

    #[test]
    fn fixed_array_wire_round_trips_without_reencoding_other_members() -> Result<()> {
        let hash = "ab".repeat(32);
        let hash_case = |tag| [vec![tag, 64], hash.as_bytes().to_vec()].concat();
        for (logical, expected) in [
            (json!("U32"), vec![10, 3, b'U', b'3', b'2']),
            (json!({"struct_impl_hash": hash}), hash_case(18)),
            (json!({"type_hash": hash}), hash_case(26)),
            (json!({"constant_hash": hash}), hash_case(34)),
            (json!(["U32"]), vec![42, 5, 10, 3, b'U', b'3', b'2']),
            (json!({"fixed_array":{"element":"I64","length":3}}), vec![50, 7, 10, 3, b'I', b'6', b'4', 16, 3]),
        ] {
            let encoded = wire::MemberType::read(Some(&logical))?.encode_to_vec();
            assert_eq!(encoded, expected, "{logical}");
            let decoded = wire::MemberType::decode(encoded.as_slice()).unwrap();
            assert_eq!(decoded.logical()?, Some(logical));
        }
        let logical = json!({"fixed_array":{"element":"I64","length":3}});
        let decoded = wire::MemberType::read(Some(&logical))?;
        assert_eq!(decoded.proto_json(), Some(json!({"fixedArray":{"element":"I64","length":"3"}})));
        Ok(())
    }

    #[test]
    fn fixed_array_wire_refuses_malformed_extents_and_payloads() {
        for array in [
            json!({"element":"I64","length":0}),
            json!({"element":"I64","length":-1}),
            json!({"element":"I64","length":u64::MAX}),
            json!({"element":"I64","length": "3"}),
            json!({"element":"[I64; 3]","length":1}),
            json!({"element":"USize","length":3}),
            json!({"element":"F80","length":3}),
            json!({"element":"I64","length":3,"stride":8}),
            json!({"element":"I64"}),
        ] {
            let value = json!({"fixed_array": array});
            assert!(wire::MemberType::read(Some(&value)).is_err(), "{value}");
        }
        let missing_length = [50, 5, 10, 3, b'I', b'6', b'4'];
        assert!(wire::MemberType::decode(missing_length.as_slice()).unwrap().logical().is_err());
    }
}
