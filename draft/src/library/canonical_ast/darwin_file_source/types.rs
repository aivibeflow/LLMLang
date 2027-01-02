//! Resolve local nominal identities before rendering the closed Darwin grammar.
use crate::{
    constant, invalid,
    structure::{CopyPolicy, Declaration, MemberType, ResourceProfile},
    structure_layout::{ExactLayout, TargetAbiProfile},
    Package, Result,
};
use serde_json::Value;
use std::collections::BTreeMap;

fn mismatch() -> crate::Error {
    invalid("incompatible Darwin descriptor operation type")
}

pub(super) fn pin<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    let id = value[key].as_str().ok_or_else(mismatch)?;
    crate::check_hash(id)?;
    Ok(id)
}

pub(super) struct Types<'a> {
    pub package: &'a Package,
    pub owner: &'a str,
    pub layouts: &'a BTreeMap<String, ExactLayout>,
    pub profile: &'a TargetAbiProfile,
}

impl Types<'_> {
    fn record(&self, id: &str, fields: usize, policy: CopyPolicy) -> Result<Declaration> {
        let row = self.package.tables["structures"]
            .get(id)
            .ok_or_else(mismatch)?;
        let record: Declaration = serde_json::from_value(row["canonical_declaration"].clone())?;
        if record.name.rsplit_once('.').map(|(owner, _)| owner) != Some(self.owner)
            || record.copy_policy != policy
            || !record.parents.is_empty()
            || record.fields.len() != fields
            || record.variants.is_some()
            || record.contract_hash.is_some()
            || (policy == CopyPolicy::Copyable
                && (record.resource.is_some() || record.cleanup.is_some()))
        {
            return Err(mismatch());
        }
        Ok(record)
    }

    pub(super) fn access(&self, id: &str) -> Result<String> {
        let record = self.record(id, 2, CopyPolicy::Forbidden)?;
        let resource = record.resource.as_ref().ok_or_else(mismatch)?;
        if resource.profile != ResourceProfile::DarwinFileDescriptor
            || record.cleanup.is_none()
            || field(&record, &resource.field)? != &MemberType::Scalar("I32".into())
        {
            return Err(mismatch());
        }
        let access = constant_field(&record, "access")?;
        self.units(access, &["ReadOnly", "WriteOnly", "ReadWrite"])?;
        Ok(access.into())
    }

    pub(super) fn creation(&self, id: &str, access: &str) -> Result<String> {
        let record = self.record(id, 4, CopyPolicy::Copyable)?;
        if constant_field(&record, "access")? != access
            || field(&record, "append")? != &MemberType::Scalar("Bool".into())
            || field(&record, "truncate")? != &MemberType::Scalar("Bool".into())
        {
            return Err(mismatch());
        }
        let creation = constant_field(&record, "creation")?;
        self.units(creation, &["OpenExisting", "OpenOrCreate", "CreateNew"])?;
        Ok(creation.into())
    }

    pub(super) fn cause(&self, id: &str) -> Result<String> {
        let record = self.record(id, 2, CopyPolicy::Copyable)?;
        if field(&record, "transferred")? != &MemberType::Scalar("U64".into()) {
            return Err(mismatch());
        }
        Ok(constant_field(&record, "cause")?.into())
    }

    pub(super) fn units(&self, id: &str, names: &[&str]) -> Result<()> {
        let variants = names.iter().map(|name| (*name, None)).collect::<Vec<_>>();
        self.variants(id, &variants)
    }

    pub(super) fn outcome(&self, id: &str) -> Result<()> {
        self.variants(
            id,
            &[
                ("Bytes", Some("U64")),
                ("Eof", None),
                ("EmptyRequest", None),
            ],
        )
    }

    pub(super) fn variants(&self, id: &str, expected: &[(&str, Option<&str>)]) -> Result<()> {
        let row = self.package.tables["constants"]
            .get(id)
            .ok_or_else(mismatch)?;
        let name = row["name"].as_str().ok_or_else(mismatch)?;
        if name.rsplit_once('.').map(|(owner, _)| owner) != Some(self.owner) {
            return Err(mismatch());
        }
        let declaration = &row["canonical_declaration"];
        constant::validate_row(id, name, declaration)?;
        let constant::Declaration::Enum {
            variants,
            copy_policy: CopyPolicy::Copyable,
        } = serde_json::from_value(declaration.clone())?
        else {
            return Err(mismatch());
        };
        if variants.len() != expected.len()
            || !variants.iter().zip(expected).all(|(v, (name, payload))| {
                v.name == *name
                    && v.payload
                        .iter()
                        .map(String::as_str)
                        .eq(payload.iter().copied())
            })
        {
            return Err(mismatch());
        }
        Ok(())
    }
}

fn field<'a>(record: &'a Declaration, name: &str) -> Result<&'a MemberType> {
    record
        .fields
        .iter()
        .find(|field| field.name == name)
        .map(|field| &field.kind)
        .ok_or_else(mismatch)
}

fn constant_field<'a>(record: &'a Declaration, name: &str) -> Result<&'a str> {
    let MemberType::Constant { constant_hash } = field(record, name)? else {
        return Err(mismatch());
    };
    crate::check_hash(constant_hash)?;
    Ok(constant_hash)
}
