//! ADR-059 historical evidence. Host approval covers canonical JSON digests,
//! never a package name or a file selected by an imported program.
use crate::{invalid, Result};
use sha2::{Digest, Sha256};
use serde::Deserialize;
use serde_json::Value;
use std::{io::Read, path::Path, sync::OnceLock};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Primitive {
    pub version: String,
    pub implementation: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Packets<T> {
    pub transfer: T,
    pub lseek: T,
    pub metadata: T,
    pub scalars: T,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalogs {
    pub transfer: String,
    pub descriptor: String,
    pub io: String,
    pub lseek: String,
    pub metadata: String,
    pub scalars: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    schema: String,
    pub archived_primitive: Primitive,
    pub packets: Packets<String>,
    pub catalogs: Catalogs,
}

pub struct Archive {
    pub approval: Approval,
    pub packets: Packets<Value>,
}

impl Archive {
    // The other approved facts require specific correspondence checks.
    // They are not entries of the general syscall registry.
    pub fn permits_registry(&self, digest: &str) -> bool {
        let catalog = &self.approval.catalogs;
        digest == catalog.transfer
            || digest == catalog.descriptor
            || digest == catalog.io
    }
}

fn authenticated(path: &Path, digest: &str) -> Result<Value> {
    let bad = || invalid("Linux syscall evidence differs from the operator approval");
    if !path.is_file() {
        return Err(bad());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(1048577)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 1048576 {
        return Err(bad());
    }
    let value: Value = serde_json::from_slice(&bytes)?;
    if format!("{:x}", Sha256::digest(serde_json::to_vec(&value)?)) != digest {
        return Err(bad());
    }
    Ok(value)
}

/// Check an archive against an explicit digest without installing it.
pub fn load(directory: &Path, digest: &str) -> Result<Archive> {
    let approval: Approval =
        serde_json::from_value(authenticated(&directory.join("approvals.json"), digest)?)?;
    if approval.schema != "llmlang-linux-x86_64-approvals/v1" {
        return Err(invalid("unsupported Linux syscall approval schema"));
    }
    let catalogs = &approval.catalogs;
    for pin in [
        &approval.archived_primitive.version,
        &approval.archived_primitive.implementation,
        &catalogs.transfer,
        &catalogs.descriptor,
        &catalogs.io,
        &catalogs.metadata,
        &catalogs.lseek,
        &catalogs.scalars,
    ] {
        crate::check_hash(pin)?;
    }
    let pins = &approval.packets;
    let packets = Packets {
        transfer: authenticated(&directory.join("linux_transfer.json"), &pins.transfer)?,
        metadata: authenticated(&directory.join("linux_metadata.json"), &pins.metadata)?,
        lseek: authenticated(&directory.join("linux_lseek.json"), &pins.lseek)?,
        scalars: authenticated(&directory.join("linux_scalars.json"), &pins.scalars)?,
    };
    Ok(Archive { approval, packets })
}

/// The process-wide operator selection shared by SPG replay and the server.
pub fn selected() -> Result<&'static Archive> {
    static CACHE: OnceLock<std::result::Result<Archive, String>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let digest = std::env::var("LLMLANG_LINUX_APPROVAL_DIGEST")
                .map_err(|_| "missing LLMLANG_LINUX_APPROVAL_DIGEST")?;
            let review = super::selected().map_err(|err| err.to_string())?;
            load(&review.evidence_directory, &digest).map_err(|err| err.to_string())
        })
        .as_ref()
        .map_err(|message| invalid(message.clone()))
}

impl Archive {
    /// Decode the historical packet layouts here. A declaration supplies only
    /// a signature preimage, never implementation or contract evidence.
    pub(crate) fn declaration(
        &self, family: crate::canonical_ast::scoped_syscall::Family, role: &str, pin: &str,
    ) -> Result<&str> {
        use crate::canonical_ast::scoped_syscall::Family;
        let (row, key) = match family {
            Family::Transfer => (&self.packets.transfer["transfers"][role]["unified_candidate"], "function_signature_hash"),
            Family::Descriptor => (&self.packets.transfer["descriptors"][role], "signature_hash"),
            Family::Metadata => (&self.packets.metadata["wrappers"][role], "signature_hash"),
            // This historical format has one unkeyed wrapper. Its signature
            // must not be reused by another role with the same ABI.
            Family::Seek => {
                let wrapper = &self.packets.lseek["wrapper"];
                let number = wrapper["comparison"]["canonical_ast"]["body"]["number_operand"]
                    .as_u64().and_then(|n| u16::try_from(n).ok())
                    .ok_or_else(|| invalid("missing reviewed operation number"))?;
                let (declared, kind, _) = crate::canonical_ast::scoped_syscall::declaration(number)?;
                if kind != family || declared != role {
                    return Err(invalid("reviewed operation differs from selected declaration"));
                }
                (wrapper, "signature_hash")
            }
            Family::Scalar => (&self.packets.scalars["wrappers"][role], "signature_hash"),
        };
        if row[key] != pin {
            return Err(invalid("missing or stale reviewed descriptor signature"));
        }
        row["signature"].as_str().ok_or_else(|| invalid("missing reviewed descriptor prototype"))
    }
}

#[test]
fn unkeyed_seek_packet_cannot_supply_another_roles_declaration() -> Result<()> {
    use crate::canonical_ast::scoped_syscall::Family;
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/linux-x86_64");
    let approval: Value = serde_json::from_slice(&std::fs::read(directory.join("approvals.json"))?)?;
    let digest = format!("{:x}", Sha256::digest(serde_json::to_vec(&approval)?));
    let mut archive = load(&directory, &digest)?;
    let wrapper = &archive.packets.lseek["wrapper"];
    let pin = wrapper["signature_hash"].as_str().unwrap().to_owned();
    assert_eq!(archive.declaration(Family::Seek, "lseek", &pin)?, wrapper["signature"]);
    assert!(archive.declaration(Family::Seek, "another_seek", &pin).is_err());
    let number = &mut archive.packets.lseek["wrapper"]["comparison"]["canonical_ast"]["body"]["number_operand"];
    *number = serde_json::json!(1);
    assert!(archive.declaration(Family::Seek, "lseek", &pin).is_err());
    Ok(())
}
