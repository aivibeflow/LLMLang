//! Single-principal, Linux File comparison profile. Only a committed selection
//! can reach the channel. Neither a path nor a receipt is an admission token.
use super::*;
use llmlang_spg::semantic_identity::SemanticFunction;
use std::os::{
    fd::{AsRawFd, OwnedFd},
    unix::net::UnixDatagram,
};
use std::process::{Command, Stdio};
use std::time::Duration;

#[allow(dead_code)]
mod channel;
mod unit;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    package_name: String,
    expected_version_hash: String,
    target: String,
    stage: String,
    expected_unit_digest: Option<String>,
}

fn refused() -> ServerError {
    validation("verified scalar unit has unsupported or incomplete evidence")
}
fn fields(out: &mut Vec<u8>, fields: &[&[u8]]) -> Result<()> {
    for f in fields {
        out.extend(u16::try_from(f.len()).map_err(validation)?.to_le_bytes());
        out.extend(*f);
    }
    Ok(())
}
fn string(v: &Value) -> Result<&str> {
    v.as_str().ok_or_else(refused)
}

impl Server {
    pub(super) fn emit_verified_scalar_unit(&self, args: Request) -> Result<Value> {
        let stage = match args.stage.as_str() {
            "stage1" => "LLMLANG_VERIFIED_STAGE1",
            "stage2" => "LLMLANG_VERIFIED_STAGE2",
            _ => return Err(refused()),
        };
        if args.target != "linux-x86_64" {
            return Err(refused());
        }
        let (_, program) = self
            .active_unified(&args.package_name)?
            .ok_or_else(refused)?;
        let version = Self::unified_version_hash(program)?;
        if version != args.expected_version_hash {
            return Err(ServerError::new(
                "MissingDependency",
                "stale scalar unit version",
            ));
        }
        self.check_live_snapshot(program)?;
        let t = &program.tables;
        let count = t["functions"].len();
        if !(2..=4).contains(&count)
            || t["interfaces"].len() != count
            || t["bindings"].len() != count
            || t.iter().any(|(k, v)| {
                !v.is_empty()
                    && !matches!(
                        k.as_str(),
                        "functions"
                            | "function_signatures"
                            | "interfaces"
                            | "bindings"
                            | "contracts"
                            | "contract_rules"
                            | "versions"
                            | "verification_runs"
                            | "verification_obligations"
                    )
            })
            || program.selection.entry_point.is_some()
            || program.publication_inputs()?["imports"] != json!({})
            || t["contract_rules"].values().any(|r| r["kind"] != "ensures")
        {
            return Err(refused());
        }
        publication::check_revision(self, program)?;
        changes::check_identities(&program.name, &program.package(), &program.selection)?;
        let package = self.validate(program)?;
        let report = self.backend("verify", program, &package, None)?;
        let checks = &report["report"];
        if report["ok"] != true
            || checks["status"] != "VERIFIED"
            || checks["checks"].as_array().map(Vec::len) != Some(count)
            || checks["calls"].as_array().map(Vec::len) != Some(1)
            || checks["no_behavioral_obligations"] != json!([])
            || checks["primitive_boundaries"] != json!([])
        {
            return Err(refused());
        }
        let query = string(&checks["boogie_source_sha256"])?.to_owned();
        // Reproject the current evidence with the normal recorder on a private
        // copy. Historical successes cannot stand in for fresh obligations.
        let mut current = program.clone();
        let mut verification = json!({"report":report});
        verification_runs::record(self, &mut current, &mut verification)?;
        let obs = &t["verification_obligations"];
        let ids = verification["run_ids"].as_array().ok_or_else(refused)?;
        if obs.len() != 2 * count + 1
            || obs != &current.tables["verification_obligations"]
            || ids.len() != obs.len()
        {
            return Err(refused());
        }
        let mut covered = BTreeSet::new();
        for id in ids {
            let run = &current.tables["verification_runs"][string(id)?];
            let subject = string(&run["obligation_hash"])?;
            if run["status"] != "VERIFIED"
                || !covered.insert(subject)
                || !obs.contains_key(subject)
                || !t["verification_runs"]
                    .values()
                    .any(|v| v["obligation_hash"] == subject && v["status"] == "VERIFIED")
            {
                return Err(refused());
            }
        }
        let snapshot = hash(&("llmlang-scalar-snapshot/v1", program))?;
        let evidence = json!({"package":program.name,"version":version,"snapshot":snapshot,
            "query":query,"obligations":obs,"target":args.target,"compiler":unit::COMPILER,
            "bindings":t["bindings"],"input_status":"VERIFIED","compiler_status":"unchecked"});
        let mut bytes = vec![];
        let proof = hash(&evidence)?;
        fields(
            &mut bytes,
            &[
                program.name.as_bytes(),
                unit::COMPILER.as_bytes(),
                version.as_bytes(),
                snapshot.as_bytes(),
                proof.as_bytes(),
            ],
        )?;
        let mut selected = BTreeMap::new();
        for binding in t["bindings"].values() {
            let interface = string(&binding["interface_hash"])?;
            let input = &t["interfaces"][interface];
            let name = string(&input["name"])?;
            let pin = string(&binding["impl_hash"])?;
            let row = &t["functions"][pin];
            if binding["version_hash"] != version
                || binding["arch"] != ""
                || binding["os"] != ""
                || row["arch"] != ""
                || row["os"] != ""
                || input["function_signature_hash"] != row["function_signature_hash"]
                || input["public_contract_hash"] != row["provided_contract_hash"]
                || !t["contract_rules"]
                    .values()
                    .any(|r| r["contract_hash"] == input["public_contract_hash"])
                || selected.insert(name, (interface, pin)).is_some()
            {
                return Err(refused());
            }
        }
        let (calls, imports) = obligations::from_ir(&package)?;
        if !imports.is_empty() || calls.values().map(BTreeSet::len).sum::<usize>() != 1 {
            return Err(refused());
        }
        for (name, (interface, pin)) in selected {
            let row = &t["functions"][pin];
            let f = SemanticFunction::from_row(pin, row).map_err(validation)?;
            let body = f.named_text.ok_or_else(refused)?.text;
            let sig = string(
                &t["function_signatures"][&f.function_signature_hash]["function_signature_content"],
            )?;
            let mut authority = vec![1];
            for call in calls.get(pin).into_iter().flatten() {
                let callee = &t["functions"][&call.callee_impl_hash];
                if call.binding.is_some()
                    || callee["provided_contract_hash"] != call.required_contract_hash
                {
                    return Err(refused());
                }
                let signature = string(
                    &t["function_signatures"][string(&callee["function_signature_hash"])?]
                        ["function_signature_content"],
                )?;
                authority.extend(
                    bootstrap_package_entry::call_ticket(
                        call,
                        unit::abi(signature).ok_or_else(refused)?,
                        None,
                    )
                    .ok_or_else(refused)?,
                );
            }
            fields(
                &mut bytes,
                &[
                    name.as_bytes(),
                    pin.as_bytes(),
                    f.provided_contract_hash.as_bytes(),
                    interface.as_bytes(),
                    f.function_signature_hash.as_bytes(),
                    f.body_hash.as_bytes(),
                    sig.as_bytes(),
                    unit::digest(body.as_bytes()).as_bytes(),
                    body.as_bytes(),
                    &authority,
                ],
            )?;
        }
        let members = unit::parse(&bytes).ok_or_else(refused)?;
        let digest = unit::digest(&bytes);
        if args.expected_unit_digest.is_some_and(|d| d != digest) {
            return Err(validation("stale verified scalar receipt"));
        }
        let (stage_sha256, rust) = invoke(stage, &bytes)?;
        check_output(&members, &rust)?;
        Ok(
            json!({"unit_digest":digest,"stage_sha256":stage_sha256,"rust_sha256":unit::digest(rust.as_bytes()),"rust":rust,"evidence":evidence}),
        )
    }
}

fn invoke(stage: &str, unit: &[u8]) -> Result<(String, String)> {
    let path = std::env::var(stage)
        .map_err(|_| validation("verified scalar compiler is not installed"))?;
    let expected = std::env::var(format!("{stage}_SHA256")).map_err(|_| refused())?;
    // Execute the same opened image even if the installation path is replaced.
    let image = std::fs::File::open(&path)?;
    let executable = format!("/proc/self/fd/{}", image.as_raw_fd());
    let sha = channel::executable(&executable)?;
    if expected != format!("{:x}", sha2::digest::Output::<Sha256>::from(sha)) {
        return Err(validation("changed scalar compiler"));
    }
    let (server, worker) = UnixDatagram::pair()?;
    server.set_read_timeout(Some(Duration::from_secs(15)))?;
    worker.set_read_timeout(Some(Duration::from_secs(15)))?;
    let mut child = Command::new(&executable)
        .env_clear()
        .arg(channel::SELECTOR)
        .stdin(OwnedFd::from(worker))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let send = || -> Result<()> {
        let mut nonce = [0u8; 32];
        if server.recv(&mut nonce)? != 32
            || channel::executable(&format!("/proc/{}/exe", child.id()))? != sha
        {
            return Err(refused());
        }
        let packet = [&nonce[..], channel::MAGIC, &sha[..], unit].concat();
        if packet.len() > channel::LIMIT || server.send(&packet)? != packet.len() {
            return Err(refused());
        }
        Ok(())
    };
    if let Err(e) = send() {
        let _ = child.kill();
        let _ = child.wait();
        return Err(e);
    }
    let output = child.wait_with_output()?;
    if !output.status.success() || !output.stderr.is_empty() || output.stdout.len() > 65536 {
        return Err(validation("verified scalar compiler refused input"));
    }
    Ok((
        expected,
        String::from_utf8(output.stdout).map_err(validation)?,
    ))
}

fn check_output(members: &[unit::Member<'_>], rust: &str) -> Result<()> {
    use quote::ToTokens;
    let file = syn::parse_file(rust).map_err(validation)?;
    if file.items.len() != members.len() || !file.attrs.is_empty() {
        return Err(refused());
    }
    for (item, m) in file.items.iter().zip(members) {
        let syn::Item::Fn(f) = item else {
            return Err(refused());
        };
        let ty = unit::width(m.signature).ok_or_else(refused)?.to_lowercase();
        let expected=syn::parse_str::<syn::Signature>(&format!("fn llmlang_source_{}(v_left:{ty},v_right:{ty},)->core::result::Result<{ty},LlmlangError>",m.implementation)).map_err(validation)?;
        if !matches!(f.vis, syn::Visibility::Public(_))
            || !f.attrs.is_empty()
            || f.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
        {
            return Err(refused());
        }
        if m.authority.len() > 1 {
            let target = std::str::from_utf8(&m.authority[1..65]).map_err(validation)?;
            let block = syn::parse_str::<syn::Block>(&format!(
                "{{ return Ok(llmlang_source_{target}(v_right,v_left)?); }}"
            ))
            .map_err(validation)?;
            if f.block.to_token_stream().to_string() != block.to_token_stream().to_string() {
                return Err(validation("wrong scalar call target or order"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> Vec<u8> {
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        let c = "c".repeat(64);
        let sig = "(left: U8, right: U8) -> U8";
        let mut bytes = vec![];
        fields(
            &mut bytes,
            &[
                b"p",
                unit::COMPILER.as_bytes(),
                a.as_bytes(),
                b.as_bytes(),
                c.as_bytes(),
            ],
        )
        .unwrap();
        let mut ticket = vec![1];
        ticket.extend(a.as_bytes());
        ticket.extend(c.as_bytes());
        ticket.extend(unit::abi(sig).unwrap());
        ticket.extend([0; 96]);
        let caller = format!("{{ return call(\"{a}\", \"{c}\", right, left); }}");
        for (name, pin, body, auth) in [
            (
                "p.a",
                &a,
                "{ if (left < right) { return left; } return (left - right); }",
                &[1u8][..],
            ),
            ("p.b", &b, &caller, &ticket[..]),
        ] {
            fields(
                &mut bytes,
                &[
                    name.as_bytes(),
                    pin.as_bytes(),
                    c.as_bytes(),
                    b.as_bytes(),
                    b.as_bytes(),
                    b.as_bytes(),
                    sig.as_bytes(),
                    unit::digest(body.as_bytes()).as_bytes(),
                    body.as_bytes(),
                    auth,
                ],
            )
            .unwrap();
        }
        bytes
    }

    #[test]
    fn reject_wrong_ticket_and_incomplete_frames() {
        let bytes = input();
        assert!(unit::parse(&bytes).is_some());
        for at in [0, 64, 128, 129, 130, 146, 241] {
            let mut bad = bytes.clone();
            bad[bytes.len() - 242 + at] ^= 1;
            assert!(unit::parse(&bad).is_none());
        }
        for n in 0..bytes.len() {
            assert!(unit::parse(&bytes[..n]).is_none())
        }
        let mut bad = bytes;
        let index = bad.windows(5).position(|s| s == b"right").unwrap();
        bad[index] = b'R';
        assert!(unit::parse(&bad).is_none());
    }

    #[test]
    fn reject_partial_wrong_abi_or_missing_symbols() {
        let bytes = input();
        let rows = unit::parse(&bytes).unwrap();
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        let head = |id: &str| {
            format!("pub fn llmlang_source_{id}(v_left:u8,v_right:u8,)->core::result::Result<u8,LlmlangError>")
        };
        let first = format!(
            "{}{{ if v_left<v_right{{return Ok(v_left);}} return Ok(v_left-v_right); }}",
            head(&a)
        );
        let both = format!(
            "{first}{}{{return Ok(llmlang_source_{a}(v_right,v_left)?);}}",
            head(&b)
        );
        check_output(&rows, &both).unwrap();
        for bad in [
            first,
            both.replace("u8", "u64"),
            both.replace(&a, &b),
            both.replace("v_right,v_left", "v_left,v_right"),
            format!("{both} fn extra(){{}}"),
        ] {
            assert!(check_output(&rows, &bad).is_err());
        }
    }
}
