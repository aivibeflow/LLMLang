use crate::{invalid, Error, Result};
use prost::Message;

mod typed;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

#[allow(clippy::enum_variant_names)]
mod wire {
    include!(concat!(env!("OUT_DIR"), "/llmlang.spg.storage.v7.rs"));
}

use wire::{legacy_value::Kind, LegacyField as Field, LegacyList as List, LegacyObject as Object, LegacyValue as WireValue};

impl Object {
    fn encode_fields(fields: &Map<String, Value>, depth: usize) -> Result<Self> {
        let mut sorted: Vec<_> = fields.iter().collect();
        sorted.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
        let fields = sorted
            .into_iter()
            .map(|(key, value)| {
                Ok(Field {
                    key: key.clone(),
                    value: Some(WireValue::from_value(value, depth)?),
                })
            })
            .collect::<Result<_>>()?;
        Ok(Self { fields })
    }

    fn logical(&self) -> Result<Map<String, Value>> {
        let mut values = Map::new();
        let mut previous = None;
        for field in &self.fields {
            if previous.is_some_and(|key: &str| key >= field.key.as_str()) {
                return Err(invalid("duplicate or unordered Protobuf object fields"));
            }
            previous = Some(field.key.as_str());
            values.insert(
                field.key.clone(),
                field
                    .value
                    .as_ref()
                    .ok_or_else(|| invalid("missing Protobuf field value"))?
                    .logical()?,
            );
        }
        Ok(values)
    }

    fn proto_json(&self) -> Value {
        if self.fields.is_empty() {
            return json!({});
        }
        let fields: Vec<_> = self
            .fields
            .iter()
            .map(|field| {
                let mut result = Map::new();
                if !field.key.is_empty() {
                    result.insert("key".into(), json!(field.key));
                }
                result.insert("value".into(), field.value.as_ref().unwrap().proto_json());
                result
            })
            .collect();
        json!({"fields": fields})
    }
}

impl WireValue {
    fn from_value(value: &Value, depth: usize) -> Result<Self> {
        if depth > 24 {
            return Err(invalid("record exceeds nesting limit"));
        }
        let kind = match value {
            Value::Null => Kind::NullValue(true),
            Value::Bool(value) => Kind::BoolValue(*value),
            Value::Number(value) => Kind::IntValue(
                value
                    .as_i64()
                    .ok_or_else(|| invalid("record number must be a signed 64-bit integer"))?,
            ),
            Value::String(value) => Kind::StringValue(value.clone()),
            Value::Array(values) => Kind::ListValue(List {
                values: values
                    .iter()
                    .map(|value| Self::from_value(value, depth + 1))
                    .collect::<Result<_>>()?,
            }),
            Value::Object(fields) => Kind::ObjectValue(Object::encode_fields(fields, depth + 1)?),
        };
        Ok(Self { kind: Some(kind) })
    }

    fn logical(&self) -> Result<Value> {
        Ok(match &self.kind {
            Some(Kind::NullValue(true)) => Value::Null,
            Some(Kind::BoolValue(value)) => json!(value),
            Some(Kind::IntValue(value)) => json!(value),
            Some(Kind::StringValue(value)) => json!(value),
            Some(Kind::ListValue(list)) => Value::Array(
                list.values
                    .iter()
                    .map(Self::logical)
                    .collect::<Result<_>>()?,
            ),
            Some(Kind::ObjectValue(object)) => Value::Object(object.logical()?),
            _ => return Err(invalid("invalid or missing Protobuf value kind")),
        })
    }

    fn proto_json(&self) -> Value {
        match self.kind.as_ref().unwrap() {
            Kind::NullValue(value) => json!({"nullValue": value}),
            Kind::BoolValue(value) => json!({"boolValue": value}),
            Kind::IntValue(value) => json!({"intValue": value.to_string()}),
            Kind::StringValue(value) => json!({"stringValue": value}),
            Kind::ListValue(list) if list.values.is_empty() => json!({"listValue": {}}),
            Kind::ListValue(list) => json!({"listValue": {"values": list.values.iter()
                .map(Self::proto_json).collect::<Vec<_>>()}}),
            Kind::ObjectValue(object) => json!({"objectValue": object.proto_json()}),
        }
    }
}

/// Compute the logical Content Hash independently of the table encoding.
pub fn content_hash(key: &str, row: &Value) -> Result<String> {
    if key.is_empty() {
        return Err(invalid("record key is empty"));
    }
    let fields = row.as_object().ok_or_else(|| invalid("record content must be an object"))?;
    for value in fields.values() {
        validate_logical_value(value, 0)?;
    }
    Ok(hex::encode(digest(key, row)?))
}

// Preserve the logical Content Hash domain without using the legacy wire codec.
fn validate_logical_value(value: &Value, depth: usize) -> Result<()> {
    if depth > 24 {
        return Err(invalid("record exceeds nesting limit"));
    }
    match value {
        Value::Number(number) if number.as_i64().is_none() => {
            return Err(invalid("record number must be a signed 64-bit integer"));
        }
        Value::Array(values) => {
            for child in values {
                validate_logical_value(child, depth + 1)?;
            }
        }
        Value::Object(fields) => {
            for child in fields.values() {
                validate_logical_value(child, depth + 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn canonical_json(value: &Value, output: &mut Vec<u8>) -> Result<()> {
    match value {
        Value::Object(fields) => {
            output.push(b'{');
            let fields: std::collections::BTreeMap<_, _> = fields.iter().collect();
            for (index, (key, value)) in fields.into_iter().enumerate() {
                if index > 0 {
                    output.push(b',');
                }
                serde_json::to_writer(&mut *output, key)?;
                output.push(b':');
                canonical_json(value, output)?;
            }
            output.push(b'}');
        }
        Value::Array(values) => {
            output.push(b'[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    output.push(b',');
                }
                canonical_json(value, output)?;
            }
            output.push(b']');
        }
        _ => serde_json::to_writer(output, value)?,
    }
    Ok(())
}

pub(crate) fn digest(key: &str, row: &Value) -> Result<[u8; 32]> {
    let mut material = b"llmlang-spg-content/v1\0".to_vec();
    canonical_json(&json!({"key": key, "content": row}), &mut material)?;
    Ok(Sha256::digest(material).into())
}

trait Column: Sized {
    fn read(value: Option<&Value>) -> Result<Self>;
    fn logical(&self) -> Result<Option<Value>>;
    fn proto_json(&self) -> Option<Value>;
}

impl<T: Column> Column for Option<T> {
    fn read(value: Option<&Value>) -> Result<Self> {
        value.map(|value| T::read(Some(value))).transpose()
    }

    fn logical(&self) -> Result<Option<Value>> {
        match self {
            Some(value) => value.logical(),
            None => Ok(None),
        }
    }

    fn proto_json(&self) -> Option<Value> {
        self.as_ref().and_then(T::proto_json)
    }
}

impl<T: Column> Column for Vec<T> {
    fn read(value: Option<&Value>) -> Result<Self> {
        value
            .and_then(Value::as_array)
            .ok_or_else(|| invalid("expected array column"))?
            .iter()
            .map(|element| T::read(Some(element)))
            .collect()
    }

    fn logical(&self) -> Result<Option<Value>> {
        let values = self
            .iter()
            .map(|element| {
                element
                    .logical()?
                    .ok_or_else(|| invalid("missing repeated column element"))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(Value::Array(values)))
    }

    fn proto_json(&self) -> Option<Value> {
        (!self.is_empty()).then(|| Value::Array(self.iter().filter_map(T::proto_json).collect()))
    }
}

// The generated repeated fields contain concrete strings or messages, so their
// individual element conversions use the same rules as present singular fields.
impl Column for String {
    fn read(value: Option<&Value>) -> Result<Self> {
        value
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| invalid("expected string column"))
    }
    fn logical(&self) -> Result<Option<Value>> {
        Ok(self.proto_json())
    }
    fn proto_json(&self) -> Option<Value> {
        Some(json!(self))
    }
}

impl Column for WireValue {
    fn read(value: Option<&Value>) -> Result<Self> {
        WireValue::from_value(value.ok_or_else(|| invalid("missing value"))?, 0)
    }
    fn logical(&self) -> Result<Option<Value>> {
        WireValue::logical(self).map(Some)
    }
    fn proto_json(&self) -> Option<Value> {
        Some(WireValue::proto_json(self))
    }
}

fn scalar_name(value: i32) -> Result<&'static str> {
    wire::ConstantScalar::try_from(value)
        .ok()
        .filter(|kind| *kind as i32 != 0)
        .map(|kind| kind.as_str_name())
        .ok_or_else(|| invalid("invalid constant scalar type"))
}

fn scalar_number(name: &str) -> Result<i32> {
    wire::ConstantScalar::from_str_name(name)
        .map(|kind| kind as i32)
        .filter(|number| *number != 0)
        .ok_or_else(|| invalid("invalid constant scalar type"))
}

fn native_scalar_token(kind: &str) -> &str {
    if kind == "Bool" { "BOOL" } else { kind }
}

fn semantic_scalar_token(kind: &str) -> &str {
    if kind == "BOOL" { "Bool" } else { kind }
}

impl Column for wire::ConstantDeclaration {
    fn read(value: Option<&Value>) -> Result<Self> {
        use super::{constant::{self, Declaration}, structure::CopyPolicy};
        use wire::{constant_declaration::Kind, constant_literal::Value as Scalar};

        let value = value.ok_or_else(|| invalid("missing constant declaration"))?;
        let declaration: Declaration = serde_json::from_value(value.clone())?;
        let kind = match declaration {
            Declaration::Literal { kind, value } => {
                constant::validate_literal(&kind, &value)?;
                let scalar = match kind.as_bytes().first() {
                    Some(b'B') => Scalar::BoolValue(value.as_bool().expect("validated Boolean")),
                    Some(b'I') => Scalar::SignedValue(
                        value.as_str().expect("validated signed integer")
                            .parse().expect("validated signed integer"),
                    ),
                    Some(b'U') => Scalar::UnsignedValue(
                        value.as_str().expect("validated unsigned integer")
                            .parse().expect("validated unsigned integer"),
                    ),
                    _ => return Err(invalid("invalid literal constant type")),
                };
                Kind::Literal(wire::ConstantLiteral {
                    r#type: scalar_number(native_scalar_token(&kind))?,
                    value: Some(scalar),
                })
            }
            Declaration::Enum { variants, copy_policy } => {
                super::structure::validate_variants(&variants)?;
                let variants = variants.into_iter().map(|variant| {
                    let payload = variant.payload.iter()
                        .map(|kind| scalar_number(native_scalar_token(kind)))
                        .collect::<Result<_>>()?;
                    Ok(wire::ConstantVariant { name: variant.name, payload })
                }).collect::<Result<_>>()?;
                Kind::Enumeration(wire::ConstantEnum {
                    copy_forbidden: copy_policy == CopyPolicy::Forbidden,
                    variants,
                })
            }
        };
        Ok(Self { kind: Some(kind) })
    }

    fn logical(&self) -> Result<Option<Value>> {
        use super::{constant::{self, Declaration, Variant}, structure::CopyPolicy};
        use wire::{constant_declaration::Kind, constant_literal::Value as Scalar};

        let declaration = match self.kind.as_ref().ok_or_else(|| invalid("missing constant declaration kind"))? {
            Kind::Literal(literal) => {
                let kind = semantic_scalar_token(scalar_name(literal.r#type)?);
                let value = match &literal.value {
                    Some(Scalar::BoolValue(value)) if kind == "Bool" => json!(value),
                    Some(Scalar::SignedValue(value)) if kind.starts_with('I') => json!(value.to_string()),
                    Some(Scalar::UnsignedValue(value)) if kind.starts_with('U') => json!(value.to_string()),
                    _ => return Err(invalid("literal value does not match its constant scalar type")),
                };
                constant::validate_literal(kind, &value)?;
                Declaration::Literal { kind: kind.into(), value }
            }
            Kind::Enumeration(enumeration) => {
                let variants = enumeration.variants.iter().map(|variant| {
                    let payload = variant.payload.iter()
                        .map(|kind| scalar_name(*kind).map(semantic_scalar_token).map(str::to_owned))
                        .collect::<Result<_>>()?;
                    Ok(Variant { name: variant.name.clone(), payload })
                }).collect::<Result<Vec<_>>>()?;
                let copy_policy = if enumeration.copy_forbidden { CopyPolicy::Forbidden } else { CopyPolicy::Copyable };
                super::structure::validate_variants(&variants)?;
                Declaration::Enum { copy_policy, variants }
            }
        };
        Ok(Some(serde_json::to_value(declaration)?))
    }

    fn proto_json(&self) -> Option<Value> {
        use wire::{constant_declaration::Kind, constant_literal::Value as Scalar};

        let result = match self.kind.as_ref().expect("validated constant declaration") {
            Kind::Literal(literal) => {
                let (name, value) = match literal.value.as_ref().expect("validated scalar literal") {
                    Scalar::BoolValue(value) => ("boolValue", json!(value)),
                    Scalar::SignedValue(value) => ("signedValue", json!(value.to_string())),
                    Scalar::UnsignedValue(value) => ("unsignedValue", json!(value.to_string())),
                };
                json!({"literal": {
                    "type": scalar_name(literal.r#type).expect("validated scalar type"),
                    (name): value,
                }})
            }
            Kind::Enumeration(enumeration) => {
                let variants: Vec<_> = enumeration.variants.iter().map(|variant| {
                    let mut value = json!({"name": variant.name});
                    if !variant.payload.is_empty() {
                        let payload: Vec<_> = variant.payload.iter()
                            .map(|kind| scalar_name(*kind).expect("validated variant payload"))
                            .collect();
                        value["payload"] = json!(payload);
                    }
                    value
                }).collect();
                let mut value = json!({"variants": variants});
                if enumeration.copy_forbidden {
                    value["copyForbidden"] = json!(true);
                }
                json!({"enumeration": value})
            }
        };
        Some(result)
    }
}

macro_rules! table_records {
    ($($table:literal => $variant:ident($name:ident) [$($primary:ident),+] {
        $($field:ident: ($required:literal, $json_name:literal)),* $(,)?
    }),* $(,)?) => {
        pub(crate) enum TableRecord {
            $($variant(wire::$name)),*
        }

        impl TableRecord {
            fn key(table: &str, row: &Value) -> Result<String> {
                match table {
                    $($table => {
                        let parts = [$(
                            row[stringify!($primary)].as_str()
                                .filter(|value| match stringify!($primary) {
                                    "arch" | "os" => true,
                                    _ => !value.is_empty(),
                                })
                                .ok_or_else(|| invalid(concat!($table, ": missing or invalid primary key column ", stringify!($primary))))?
                        ),+];
                        let key = parts.join(":");
                        if table == "structure_bindings" {
                            let (arch, os) = super::structure::binding_scope(row)?;
                            if !(arch.is_empty() && os.is_empty()) {
                                return Ok(format!("{key}:{arch}:{os}"));
                            }
                        }
                        Ok(key)
                    }),*
                    _ => Err(invalid(format!("unknown SPG table {table}"))),
                }
            }

            pub(crate) fn new(table: &str, key: &str, row: &Value) -> Result<Self> {
                if key.is_empty() {
                    return Err(invalid("record key is empty"));
                }
                let fields = row.as_object().ok_or_else(|| invalid("record content must be an object"))?;
                let logical_table = table.strip_prefix("typed_").unwrap_or(table);
                if table.starts_with("typed_") {
                    for value in fields.values() {
                        validate_logical_value(value, 0)?;
                    }
                }
                match table {
                    $($table => {
                        for field in fields.keys() {
                            if ![$(stringify!($field)),*].contains(&field.as_str()) {
                                return Err(invalid(format!("{table}: unknown column {field}")));
                            }
                        }
                        if matches!(logical_table, "functions" | "bindings") {
                            super::target_scope(row).map_err(|error| invalid(format!("{table}: {error}")))?;
                        }
                        for (name, value) in fields {
                            if name.ends_with("_hash") || name.ends_with("_digest") {
                                super::check_hash(value.as_str().unwrap_or_default())
                                    .map_err(|_| invalid(format!("{table}: invalid {name}")))?;
                            }
                        }
                        if logical_table == "functions" {
                            match (fields.get("canonical_body"), fields.get("c_import")) {
                                (Some(source), None) => super::signature::validate_block(source.as_str()
                                    .ok_or_else(|| invalid("canonical body must be source text"))?)?,
                                (None, Some(_)) => {}
                                _ => return Err(invalid("a function requires exactly one source body or C import declaration")),
                            }
                        }
                        if key != Self::key(table, row)? {
                            return Err(invalid(format!("{table}: row key does not match primary key columns")));
                        }
                        Ok(Self::$variant(wire::$name {
                            $($field: {
                                let value = fields.get(stringify!($field));
                                if $required && value.is_none() {
                                    return Err(invalid(concat!($table, ": missing column ", stringify!($field))));
                                }
                                Column::read(value)?
                            }),*
                        }))
                    }),*
                    _ => Err(invalid(format!("unknown SPG table {table}"))),
                }
            }

            pub(crate) fn parse(table: &str, raw: &[u8]) -> Result<(Self, String, Value)> {
                match table {
                    $($table => {
                        let record = wire::$name::decode(raw).map_err(Error::Protobuf)?;
                        let mut fields = Map::new();
                        $(if let Some(value) = Column::logical(&record.$field)? {
                            fields.insert(stringify!($field).into(), value);
                        })*
                        let row = Value::Object(fields);
                        let key = Self::key(table, &row)?;
                        if Self::new(table, &key, &row)?.encode_to_vec() != raw {
                            return Err(invalid(format!("{table}: noncanonical Protobuf record")));
                        }
                        Ok((Self::$variant(record), key, row))
                    }),*
                    _ => Err(invalid(format!("unknown SPG table {table}"))),
                }
            }

            pub(crate) fn encode_to_vec(&self) -> Vec<u8> {
                match self {
                    $(Self::$variant(record) => record.encode_to_vec()),*
                }
            }

            pub(crate) fn proto_json(&self) -> Value {
                match self {
                    $(Self::$variant(record) => {
                        let mut result = Map::new();
                        $(if let Some(value) = Column::proto_json(&record.$field) {
                            result.insert($json_name.into(), value);
                        })*
                        Value::Object(result)
                    }),*
                }
            }
        }
    };
}
table_records! {
    "versions" => Version(VersionRecord) [version_hash] {
        version_hash: (true, "versionHash"),
        version: (true, "version"),
        binding_hash: (true, "bindingHash"),
    },
    "interfaces" => Interface(InterfaceRecord) [interface_hash] {
        interface_hash: (true, "interfaceHash"),
        name: (true, "name"),
        public_contract_hash: (true, "publicContractHash"),
    },
    "exports" => Export(LegacyExportRecord) [version_hash, interface_hash] {
        version_hash: (true, "versionHash"),
        interface_hash: (true, "interfaceHash"),
        declaration: (true, "declaration"),
    },
    "function_signatures" => FunctionSignature(FunctionSignatureRecord) [function_signature_hash] {
        function_signature_hash: (true, "functionSignatureHash"),
        function_signature_content: (true, "functionSignatureContent"),
    },
    "functions" => Function(LegacyFunctionRecord) [impl_hash] {
        impl_hash: (true, "implHash"),
        function_signature_hash: (true, "functionSignatureHash"),
        canonical_body: (false, "canonicalBody"),
        c_import: (false, "cImport"),
        provided_contract_hash: (true, "providedContractHash"),
        arch: (true, "arch"),
        os: (true, "os"),
    },
    "contracts" => Contract(LegacyContractRecord) [contract_hash] {
        contract_hash: (true, "contractHash"),
        contract_kind: (true, "contractKind"),
        state_signature: (false, "stateSignature"),
        user_request_texts: (true, "userRequestTexts"),
        review_records: (true, "reviewRecords"),
    },
    "constants" => Constant(ConstantRecord) [constant_hash] {
        constant_hash: (true, "constantHash"),
        name: (true, "name"),
        canonical_declaration: (true, "canonicalDeclaration"),
    },
    "legacy_constants" => LegacyConstant(LegacyConstantRecord) [constant_hash] {
        constant_hash: (true, "constantHash"),
        name: (true, "name"),
        canonical_declaration: (true, "canonicalDeclaration"),
    },
    "contract_rules" => ContractRule(LegacyContractRuleRecord) [contract_hash, rule_hash] {
        contract_hash: (true, "contractHash"),
        rule_hash: (true, "ruleHash"),
        kind: (true, "kind"),
        error_label: (false, "errorLabel"),
        predicate: (false, "predicate"),
        check_boundary: (false, "checkBoundary"),
    },
    "bindings" => Binding(BindingRecord) [version_hash, interface_hash, arch, os] {
        version_hash: (true, "versionHash"),
        interface_hash: (true, "interfaceHash"),
        impl_hash: (true, "implHash"),
        arch: (true, "arch"),
        os: (true, "os"),
    },
    "structures" => Structure(LegacyStructureRecord) [struct_impl_hash] {
        struct_impl_hash: (true, "structImplHash"),
        type_hash: (true, "typeHash"),
        contract_hash: (false, "contractHash"),
        canonical_declaration: (true, "canonicalDeclaration"),
    },
    "structure_types" => StructureType(LegacyStructureTypeRecord) [type_hash] {
        type_hash: (true, "typeHash"),
        identity_hash: (true, "identityHash"),
        aggregate_kind: (true, "aggregateKind"),
        ordered_member_types: (true, "orderedMemberTypes"),
    },
    "structure_layouts" => StructureLayout(LegacyStructureLayoutRecord) [layout_hash] {
        layout_hash: (true, "layoutHash"),
        type_hash: (true, "typeHash"),
        target_abi_profile: (true, "targetAbiProfile"),
        layout_descriptor: (true, "layoutDescriptor"),
    },
    "structure_bindings" => StructureBinding(StructureBindingRecord) [version_hash, name] {
        version_hash: (true, "versionHash"),
        name: (true, "name"),
        struct_impl_hash: (true, "structImplHash"),
        arch: (false, "arch"),
        os: (false, "os"),
    },
    "verification_obligations" => VerificationObligation(VerificationObligationRecord) [obligation_hash] {
        obligation_hash: (true, "obligationHash"),
        kind: (true, "kind"),
        caller_impl_hash: (true, "callerImplHash"),
        callee_impl_hash: (false, "calleeImplHash"),
        struct_impl_hash: (false, "structImplHash"),
        public_contract_hash: (false, "publicContractHash"),
        caller_required_contract_hash: (false, "callerRequiredContractHash"),
        verification_context_hash: (true, "verificationContextHash"),
    },
    "verification_runs" => VerificationRun(VerificationRunRecord) [run_id] {
        run_id: (true, "runId"),
        obligation_hash: (true, "obligationHash"),
        status: (true, "status"),
        toolchain_digest: (true, "toolchainDigest"),
        evidence_ref: (true, "evidenceRef"),
        checked_at: (true, "checkedAt"),
    },
    "typed_exports" => TypedExport(ExportRecord) [version_hash, interface_hash] {
        version_hash: (true, "versionHash"),
        interface_hash: (true, "interfaceHash"),
        declaration: (true, "declaration"),
    },
    "typed_functions" => TypedFunction(FunctionRecord) [impl_hash] {
        impl_hash: (true, "implHash"),
        function_signature_hash: (true, "functionSignatureHash"),
        canonical_body: (false, "canonicalBody"),
        c_import: (false, "cImport"),
        provided_contract_hash: (true, "providedContractHash"),
        arch: (true, "arch"),
        os: (true, "os"),
    },
    "typed_contracts" => TypedContract(ContractRecord) [contract_hash] {
        contract_hash: (true, "contractHash"),
        contract_kind: (true, "contractKind"),
        state_signature: (false, "stateSignature"),
        user_request_texts: (true, "userRequestTexts"),
        review_records: (true, "reviewRecords"),
    },
    "typed_contract_rules" => TypedContractRule(ContractRuleRecord) [contract_hash, rule_hash] {
        contract_hash: (true, "contractHash"),
        rule_hash: (true, "ruleHash"),
        kind: (true, "kind"),
        error_label: (false, "errorLabel"),
        predicate: (false, "predicate"),
        check_boundary: (false, "checkBoundary"),
    },
    "typed_structures" => TypedStructure(StructureRecord) [struct_impl_hash] {
        struct_impl_hash: (true, "structImplHash"),
        type_hash: (true, "typeHash"),
        contract_hash: (false, "contractHash"),
        canonical_declaration: (true, "canonicalDeclaration"),
    },
    "typed_structure_types" => TypedStructureType(StructureTypeRecord) [type_hash] {
        type_hash: (true, "typeHash"),
        identity_hash: (true, "identityHash"),
        aggregate_kind: (true, "aggregateKind"),
        ordered_member_types: (true, "orderedMemberTypes"),
    },
    "typed_structure_layouts" => TypedStructureLayout(StructureLayoutRecord) [layout_hash] {
        layout_hash: (true, "layoutHash"),
        type_hash: (true, "typeHash"),
        target_abi_profile: (true, "targetAbiProfile"),
        layout_descriptor: (true, "layoutDescriptor"),
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{constant::{self, Declaration, Variant}, structure::CopyPolicy};

    #[test]
    fn typed_constant_rows_round_trip_across_wire_profiles() {
        let literals = [
            Declaration::Literal { kind: "Bool".into(), value: json!(false) },
            Declaration::Literal { kind: "I64".into(), value: json!(i64::MIN.to_string()) },
            Declaration::Literal { kind: "U64".into(), value: json!(u64::MAX.to_string()) },
            Declaration::Enum {
                copy_policy: CopyPolicy::Forbidden,
                variants: vec![
                    Variant { name: "None".into(), payload: Vec::new() },
                    Variant { name: "State".into(), payload: vec!["Bool".into(), "I16".into(), "U64".into()] },
                ],
            },
        ];
        for (index, declaration) in literals.into_iter().enumerate() {
            let row = constant::row(&format!("wire.Constant{index}"), &declaration).unwrap();
            let key = row["constant_hash"].as_str().unwrap();
            let old = TableRecord::new("legacy_constants", key, &row).unwrap().encode_to_vec();
            let new = TableRecord::new("constants", key, &row).unwrap().encode_to_vec();

            assert!(new.len() < old.len());
            assert_eq!(TableRecord::parse("legacy_constants", &old).unwrap().2, row);
            assert_eq!(TableRecord::parse("constants", &new).unwrap().2, row);
            assert!(TableRecord::parse("legacy_constants", &new).is_err());
            assert!(TableRecord::parse("constants", &old).is_err());
        }
    }

    #[test]
    fn legacy_and_typed_exports_have_the_same_logical_row() {
        let version = "a".repeat(64);
        let interface = "b".repeat(64);
        let key = format!("{version}:{interface}");
        let row = json!({
            "version_hash": version,
            "interface_hash": interface,
            "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_write"}
        });

        let legacy = TableRecord::new("exports", &key, &row).unwrap().encode_to_vec();
        let (_, legacy_key, legacy_row) = TableRecord::parse("exports", &legacy).unwrap();
        let typed = TableRecord::new("typed_exports", &legacy_key, &legacy_row)
            .unwrap().encode_to_vec();
        let (_, typed_key, typed_row) = TableRecord::parse("typed_exports", &typed).unwrap();
        assert!(TableRecord::parse("typed_exports", &legacy).is_err());
        assert_eq!(typed_key, key);
        assert_eq!(typed_row, row);
        assert_eq!(content_hash(&typed_key, &typed_row).unwrap(),
                   content_hash(&legacy_key, &legacy_row).unwrap());
    }

    #[test]
    fn typed_constant_codec_rejects_mismatched_values() {
        use wire::{constant_declaration::Kind, constant_literal::Value as Scalar};

        let row = constant::row("wire.Byte", &Declaration::Literal {
            kind: "U8".into(), value: json!("0"),
        }).unwrap();
        let key = row["constant_hash"].as_str().unwrap();
        let record = TableRecord::new("constants", key, &row).unwrap();
        let TableRecord::Constant(mut record) = record else { unreachable!() };
        let Some(Kind::Literal(literal)) = record.canonical_declaration.as_mut().unwrap().kind.as_mut() else {
            unreachable!()
        };
        literal.value = Some(Scalar::SignedValue(0));
        assert!(TableRecord::parse("constants", &record.encode_to_vec()).is_err());
    }
}
