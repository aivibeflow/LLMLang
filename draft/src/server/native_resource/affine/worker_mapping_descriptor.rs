// Private descriptor for the fixed worker allocator. It is deliberately
// absent from ResourceProfile, and no source syscall supplies these facts.

use super::{worker_mapping_layout as layout, PreparedTid, MAPPING_KIND};
use crate::{
    native::{self, Target, LINUX_X86_64},
    native_resource::affine::{AcquisitionOutcome, AdmittedAcquisition, Checker, Error},
    obligations::{ResolvedBinding, ResolvedCall},
    syscall_contracts::{worker_mapping_call_identity, WorkerMappingCall},
    Package, Result,
};

struct MappingDescriptor {
    map: String,
    protect: String,
    release: String,
}

// An input from the private allocator after successful mapping, protection,
// and initialization. Runtime addresses are checked for geometry only. A
// source integer, attribute, or plain syscall return cannot supply this fact.
struct PreparedMapping<'a> {
    map: &'a str,
    protect: &'a str,
    release: &'a str,
    base: usize,
    length: usize,
    control_size: usize,
    control_alignment: usize,
    tid_offset: usize,
    tid_initialized_to_zero: bool,
}

impl MappingDescriptor {
    fn resolve(
        package: &Package,
        bindings: &native::CallBindings,
        calls: [&ResolvedCall; 3],
        target: Target<'_>,
    ) -> Result<Option<Self>> {
        let [map, protect, release] = calls;
        let Some(map) = worker_mapping_call_identity(package, bindings, map, WorkerMappingCall::Map, target)?
            else { return Ok(None) };
        let Some(protect) = worker_mapping_call_identity(package, bindings, protect, WorkerMappingCall::Protect, target)?
            else { return Ok(None) };
        let Some(release) = worker_mapping_call_identity(package, bindings, release, WorkerMappingCall::Unmap, target)?
            else { return Ok(None) };
        Ok(Some(Self { map, protect, release }))
    }

    fn admit<'a>(
        &self,
        checker: &mut Checker<'a>,
        owner: &'a str,
        prepared: Option<PreparedMapping<'_>>,
    ) -> std::result::Result<Option<PreparedTid<'a>>, Error> {
        let Some(prepared) = prepared else { return Ok(None) };
        if prepared.map != self.map || prepared.protect != self.protect
            || prepared.release != self.release
            || prepared.length != layout::MAPPING_LEN || !layout::valid_mapping_range(prepared.base)
            || !layout::fits_control_page(prepared.control_size, prepared.control_alignment)
            || prepared.tid_offset != layout::TID_OFFSET || !prepared.tid_initialized_to_zero
        {
            return Err(Error::WrongWorkerCapability);
        }
        // Publish the new acquisition and its scoped TID together.
        let mut admitted = checker.clone();
        admitted.acquire(&AdmittedAcquisition { kind: MAPPING_KIND }, AcquisitionOutcome::Acquired(owner))?;
        let tid = PreparedTid::issue(&mut admitted, owner, LINUX_X86_64)?;
        *checker = admitted;
        Ok(Some(tid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{tests::private_state_directory, Server};
    use serde_json::json;
    use std::path::Path;

    fn selected_calls(package: &Package, bindings: &native::CallBindings) -> [ResolvedCall; 3] {
        let functions = &package.tables["functions"];
        let catalog = bindings.interfaces.values().find(|catalog| catalog.contains_key("syscalls.mmap")).unwrap();
        [WorkerMappingCall::Map, WorkerMappingCall::Protect, WorkerMappingCall::Unmap].map(|role| {
            let binding = &catalog[&format!("syscalls.{}", role.name())];
            let ((arch, os), implementation) = binding.select(LINUX_X86_64, functions).unwrap();
            ResolvedCall {
                callee_impl_hash: implementation.into(),
                required_contract_hash: binding.pin.required_contract_hash.clone(),
                binding: Some(ResolvedBinding {
                    target_arch: LINUX_X86_64.0.into(),
                    target_os: LINUX_X86_64.1.into(),
                    binding_arch: arch.into(),
                    binding_os: os.into(),
                    provider_inputs_hash: None,
                    interface: binding.pin.clone(),
                }),
            }
        })
    }

    #[test]
    fn approved_worker_mapping_descriptor_feeds_the_scoped_guard() {
        use super::super::{ClearedTid, CloneOutcome, Launch};
        use llmlang_spg::structure::ReceiverMode;
        use std::rc::Rc;

        let state = private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        server.import(&packages.join("builtin")).unwrap();
        let imported = server.import(&packages.join("syscalls")).unwrap();
        let workspace = server.call("open_workspace", json!({
            "snapshot_id": imported["snapshot_id"],
        })).unwrap();
        let program = &server.workspace(workspace["workspace_id"].as_str().unwrap()).unwrap().program;
        let package = server.combined_package(program).unwrap();
        let bindings = server.native_catalogs(program).unwrap();
        let [map, protect, release] = selected_calls(&package, &bindings);
        let descriptor = MappingDescriptor::resolve(&package, &bindings,
            [&map, &protect, &release], LINUX_X86_64).unwrap().unwrap();
        assert!(MappingDescriptor::resolve(&package, &bindings,
            [&map, &release, &protect], LINUX_X86_64).unwrap().is_none());
        assert!(MappingDescriptor::resolve(&package, &bindings,
            [&map, &protect, &release], ("aarch64", "linux")).unwrap().is_none());
        let mut stale = map.clone();
        stale.binding.as_mut().unwrap().interface.version_hash.push_str("-stale");
        assert!(MappingDescriptor::resolve(&package, &bindings,
            [&stale, &protect, &release], LINUX_X86_64).unwrap().is_none());

        // The standalone allocator exercises these boundary facts with real
        // syscalls. This checker test supplies the corresponding prepared edge.
        let prepared = || PreparedMapping {
            map: &descriptor.map, protect: &descriptor.protect, release: &descriptor.release,
            base: 16 * layout::PAGE, length: layout::MAPPING_LEN, control_size: 64,
            control_alignment: 8, tid_offset: layout::TID_OFFSET, tid_initialized_to_zero: true,
        };
        let mut checker = Checker::default();
        checker.enter_scope();
        assert!(descriptor.admit(&mut checker, "owner", None).unwrap().is_none());
        for invalid in [
            PreparedMapping { map: "fabricated", ..prepared() },
            PreparedMapping { base: 1, ..prepared() },
            PreparedMapping { length: layout::PAGE, ..prepared() },
            PreparedMapping { control_alignment: 2, ..prepared() },
            PreparedMapping { tid_initialized_to_zero: false, ..prepared() },
        ] {
            assert_eq!(descriptor.admit(&mut checker, "owner", Some(invalid)).unwrap_err(),
                Error::WrongWorkerCapability);
            assert_eq!(checker.use_binding("owner"), Err(Error::UnknownBinding));
        }

        let ready = descriptor.admit(&mut checker, "owner", Some(prepared())).unwrap().unwrap();
        let original = ready.resource;
        assert_eq!(descriptor.admit(&mut checker, "owner", Some(prepared())).unwrap_err(),
            Error::DuplicateBinding);
        assert!(matches!(checker.exit_scope(), Err(Error::OutstandingOwners(_))));
        assert!(matches!(ready.launch(&mut checker, CloneOutcome::Failed).unwrap(), Launch::Restored));
        assert_eq!(checker.use_binding("owner").unwrap(), original);
        let ready = PreparedTid::issue(&mut checker, "owner", LINUX_X86_64).unwrap();
        let Launch::Live(live) = ready.launch(&mut checker, CloneOutcome::Started).unwrap()
            else { panic!("expected a live prepared worker") };
        assert_eq!(checker.borrow("owner", "alias", ReceiverMode::Shared), Err(Error::Unavailable));

        // Another acquisition may eventually have the same address; its clear
        // observation cannot release this live worker's mapping.
        let other = descriptor.admit(&mut checker, "other", Some(PreparedMapping {
            base: 64 * layout::PAGE, ..prepared()
        })).unwrap().unwrap();
        let Launch::Live(other) = other.launch(&mut checker, CloneOutcome::Started).unwrap()
            else { panic!("expected a second worker") };
        let clear = |live: &super::super::LiveTid<'_>| ClearedTid {
            issuer: Rc::clone(&live.0.issuer), resource: live.0.resource, epoch: live.0.epoch,
        };
        assert_eq!(live.consume_after_clear(&mut checker, &clear(&other)), Err(Error::WrongWorkerCapability));
        let cleared = clear(&live);
        live.consume_after_clear(&mut checker, &cleared).unwrap();
        assert_eq!(live.consume_after_clear(&mut checker, &cleared), Err(Error::WrongWorkerCapability));
        other.consume_after_clear(&mut checker, &clear(&other)).unwrap();
        checker.exit_scope().unwrap();
    }
}
