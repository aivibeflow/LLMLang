//! Optional narrowing of commit_workspace. No authority to rewrite a binding.
use super::{conflict, invalid, validation, Program, Result, RevisionInput, Server};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Policy {
    Fresh,
    Candidate,
    Retained,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Guard {
    policy: Policy,
    target: String,
    interface_name: String,
    base_snapshot: String,
    base_impl_hash: String,
    base_contract_hash: String,
    interface_hash: String,
    contract_hash: String,
}

impl Server {
    pub(super) fn commit_with_selection(&mut self, mut input: Value) -> Result<Value> {
        let guard = input.as_object_mut().and_then(|map| map.remove("provider_selection"));
        let required = input.as_object_mut().and_then(|map| map.remove("required_obligations"));
        let args: RevisionInput = serde_json::from_value(input)?;
        let Some(value) = guard else { return self.commit(args, required) };
        // Explicit null must never silently remove a requested precondition.
        let guard: Guard = serde_json::from_value(value)?;
        let ws = self.checked_workspace(&args)?;
        if ws.base_snapshot != guard.base_snapshot {
            return Err(conflict("provider selection has a different base snapshot"));
        }
        let base = self.state.snapshots.get(&ws.base_snapshot)
            .ok_or_else(|| validation("missing provider selection base"))?;
        let target = llmlang_spg::BUILD_TARGETS.iter().copied()
            .find(|(arch, os)| guard.target.rsplit_once('-') == Some((*os, *arch)))
            .ok_or_else(|| invalid("unregistered provider selection target"))?;
        let binding = |program: &Program| {
            Self::native_catalog(program)?.remove(&guard.interface_name)
                .ok_or_else(|| conflict("provider selection interface is absent"))
        };
        let old = binding(base)?;
        let active = binding(&ws.program)?;
        if old.associated || active.associated {
            return Err(invalid("provider selection requires a free interface"));
        }
        let old_functions = &base.tables["functions"];
        let functions = &ws.program.tables["functions"];
        let (_, prior) = old.select(target, old_functions)?;
        if prior != guard.base_impl_hash || old.pin.required_contract_hash != guard.base_contract_hash {
            return Err(conflict("provider selection disagrees with the base binding"));
        }
        if active.pin.interface_hash != guard.interface_hash
            || active.pin.required_contract_hash != guard.contract_hash
        {
            return Err(conflict("provider selection disagrees with the current interface or contract"));
        }
        if matches!(guard.policy, Policy::Retained) && active.pin.interface_hash != old.pin.interface_hash {
            return Err(conflict("retained selection requires the original interface"));
        }
        // Never rank past an ambiguous or incompatible higher priority row.
        let ((arch, os), selected) = active.select(target, functions)?;
        if !matches!(guard.policy, Policy::Fresh) && selected != prior {
            return Err(conflict("provider selection requires the original implementation"));
        }
        let signature = old_functions[prior]["function_signature_hash"].as_str()
            .ok_or_else(|| validation("missing provider signature"))?;
        if functions[selected]["function_signature_hash"] != signature {
            return Err(conflict("provider selection signature changed"));
        }
        let receipt = json!({
            "request": guard, "workspace_id": args.workspace_id,
            "revision": args.expected_revision, "version_hash": active.pin.version_hash,
            "arch": arch, "os": os, "impl_hash": selected, "function_signature_hash": signature,
            "provided_contract_hash": functions[selected]["provided_contract_hash"],
        });
        // The exclusive server borrow spans resolution, normal verification and publication.
        let mut response = self.commit(args, required)?;
        response["provider_selection"] = receipt;
        Ok(response)
    }
}
