//! Single-principal, Linux File/SQLite comparison profile. Only a committed selection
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
struct Request {
    package_name: String,
    expected_version_hash: String,
    target: String,
    stage: String,
    #[serde(default, deserialize_with = "present_build_option")]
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

fn request(input: Value) -> Result<Request> {
    // serde accepts positional structs and treats explicit null as None.
    // Only an omitted receipt may leave the unit digest unconstrained.
    let map = input.as_object().ok_or_else(refused)?;
    if let Some(expected) = map.get("expected_unit_digest") {
        if !expected.as_str().is_some_and(unit::pin) {
            return Err(refused());
        }
    }
    Ok(serde_json::from_value(input)?)
}

impl Server {
    pub(super) fn emit_verified_scalar_unit(&self, input: Value) -> Result<Value> {
        let args = request(input)?;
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
        let stats = cache_stats::Scope::start();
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
        // Record the toolchain of this check. History remains part of the
        // snapshot and cannot authorize reuse across toolchain changes.
        let mut tools = BTreeSet::new();
        let mut covered = BTreeSet::new();
        for id in ids {
            let run = &current.tables["verification_runs"][string(id)?];
            tools.insert(string(&run["toolchain_digest"])?);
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
        if tools.len() != 1 {
            return Err(refused());
        }
        let snapshot = hash(&("llmlang-scalar-snapshot/v1", program))?;
        let evidence = json!({
            "package":program.name, "version":version, "snapshot":snapshot,
            "profile":unit::PROFILE, "toolchains":tools,
            "registry":program.manifest.language_component_registry_digest,
            "query":query, "obligations":obs, "target":args.target,
            "compiler":unit::COMPILER, "bindings":t["bindings"],
            "input_status":"VERIFIED", "compiler_status":"unchecked"
        });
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
                unit::PROFILE.as_bytes(),
                &[count as u8],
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
        self.check_live_snapshot(program)?;
        let cache = stats.report(&verification["report"]["report"]);
        cache_stats::journal("emit_verified_scalar_unit", &cache);
        Ok(json!({
            "cache_stats":cache, "unit_digest":digest, "stage_sha256":stage_sha256,
            "rust_sha256":unit::digest(rust.as_bytes()), "rust":rust, "evidence":evidence,
        }))
    }
}

fn invoke(stage: &str, unit: &[u8]) -> Result<(String, String)> {
    let path = std::env::var(stage)
        .map_err(|_| validation("verified scalar compiler is not installed"))?;
    let expected = std::env::var(format!("{stage}_SHA256")).map_err(|_| refused())?;
    // Execute the same opened image even if the installation path is replaced.
    use std::os::unix::fs::OpenOptionsExt;
    let image = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
        .open(&path)?;
    if !image.metadata()?.is_file() {
        return Err(refused());
    }
    let executable = format!("/proc/self/fd/{}", image.as_raw_fd());
    let sha = channel::executable(&executable)?;
    if expected != format!("{:x}", sha2::digest::Output::<Sha256>::from(sha)) {
        return Err(validation("changed scalar compiler"));
    }
    let (server, worker) = UnixDatagram::pair()?;
    rustix::net::sockopt::set_socket_passcred(&server, true).map_err(validation)?;
    server.set_write_timeout(Some(Duration::from_secs(15)))?;
    server.set_read_timeout(Some(Duration::from_secs(15)))?;
    worker.set_write_timeout(Some(Duration::from_secs(15)))?;
    worker.set_read_timeout(Some(Duration::from_secs(15)))?;
    let mut child = Command::new(&executable)
        .env_clear()
        .arg(channel::SELECTOR)
        .stdin(OwnedFd::from(worker))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let bytes = supervise(&mut child, Duration::from_secs(15), |pid| {
        let nonce = channel::challenge(&server, pid).ok_or_else(refused)?;
        if channel::executable(&format!("/proc/{pid}/exe"))? != sha {
            return Err(refused());
        }
        let packet = [
            &nonce[..],
            channel::MAGIC,
            &sha[..],
            &Sha256::digest(unit)[..],
            unit,
        ]
        .concat();
        if packet.len() > channel::LIMIT || server.send(&packet)? != packet.len() {
            return Err(refused());
        }
        Ok(())
    })?;
    Ok((expected, String::from_utf8(bytes).map_err(validation)?))
}

// No pipe reader threads survive a failed session. Drain both bounded pipes
// until EOF *and* successful exit, even when the child closes its pipes early.
fn supervise(
    child: &mut std::process::Child,
    timeout: Duration,
    handshake: impl FnOnce(u32) -> Result<()>,
) -> Result<Vec<u8>> {
    let result = handshake(child.id()).and_then(|()| collect(child, timeout));
    if result.is_err() {
        let _ = child.kill();
        child.wait()?;
    }
    result
}

fn collect(child: &mut std::process::Child, timeout: Duration) -> Result<Vec<u8>> {
    use rustix::fs::{fcntl_getfl, fcntl_setfl, OFlags};
    use std::io::{ErrorKind, Read};
    let mut out = child.stdout.take().ok_or_else(refused)?;
    let mut err = child.stderr.take().ok_or_else(refused)?;
    for pipe in [
        std::os::fd::AsFd::as_fd(&out),
        std::os::fd::AsFd::as_fd(&err),
    ] {
        let flags = fcntl_getfl(pipe).map_err(validation)?;
        fcntl_setfl(pipe, flags | OFlags::NONBLOCK).map_err(validation)?;
    }
    let start = std::time::Instant::now();
    let mut bytes = Vec::new();
    let mut buf = [0; 4096];
    while start.elapsed() < timeout {
        let quiet = match err.read(&mut buf) {
            Ok(0) => true,
            Ok(_) => return Err(refused()),
            Err(e) if e.kind() == ErrorKind::WouldBlock => false,
            Err(e) => return Err(e.into()),
        };
        match out.read(&mut buf) {
            Ok(0) => {
                if quiet {
                    if let Some(status) = child.try_wait()? {
                        return if status.success() {
                            Ok(bytes)
                        } else {
                            Err(refused())
                        };
                    }
                }
            }
            Ok(n) => {
                if bytes.len() + n > 65536 {
                    return Err(refused());
                }
                bytes.extend_from_slice(&buf[..n]);
                continue;
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            Err(e) => return Err(e.into()),
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Err(validation("verified scalar compiler timed out"))
}

// Consume the frozen renderer's exact byte grammar. Never parse arbitrary
// compiler output as Rust or return reconstructed source to the client.
fn check_output(members: &[unit::Member<'_>], mut rust: &str) -> Result<()> {
    let mut take = |part: &str| -> Result<()> {
        rust = rust.strip_prefix(part).ok_or_else(refused)?;
        Ok(())
    };
    for m in members {
        let ty = unit::width(m.signature).ok_or_else(refused)?.to_lowercase();
        take("pub fn llmlang_source_")?;
        take(m.implementation)?;
        take(&format!(
            "(v_left:{ty},v_right:{ty},)->core::result::Result<{ty},LlmlangError>{{"
        ))?;
        if m.authority.len() > 1 {
            take("return Ok(llmlang_source_")?;
            take(std::str::from_utf8(&m.authority[1..65]).map_err(validation)?)?;
            take("(v_right,v_left)?);}")?;
        } else {
            let (yes, no) = unit::operands(m.body).ok_or_else(refused)?;
            take("if ((v_left<v_right)){return Ok(")?;
            for (expr, end) in [(yes, ");}return Ok("), (no, ");}")] {
                take(match expr {
                    "left" => "v_left",
                    "right" => "v_right",
                    "(right - left)" => {
                        "(((v_right).checked_sub(v_left).ok_or(LlmlangError::ArithmeticOverflow)?))"
                    }
                    "(left - right)" => {
                        "(((v_left).checked_sub(v_right).ok_or(LlmlangError::ArithmeticOverflow)?))"
                    }
                    _ => return Err(refused()),
                })?;
                take(end)?;
            }
        }
    }
    if !rust.is_empty() {
        return Err(refused());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receipt_is_optional_but_never_nullable_or_positional() {
        let pin = "a".repeat(64);
        let mut args = json!({"package_name":"unit","expected_version_hash":pin,
            "target":"linux-x86_64","stage":"stage1"});
        assert!(request(args.clone()).unwrap().expected_unit_digest.is_none());
        assert!(request(json!(["unit",pin,"linux-x86_64","stage1",pin])).is_err());
        for value in [Value::Null, json!(false), json!({}), json!(""), json!("F".repeat(64))] {
            args["expected_unit_digest"] = value;
            assert!(request(args.clone()).is_err());
        }
        args["expected_unit_digest"] = json!(pin);
        assert_eq!(request(args.clone()).unwrap().expected_unit_digest, Some(pin));
        args["body"] = json!("{}");
        assert!(request(args).is_err());
    }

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
                unit::PROFILE.as_bytes(),
                &[2],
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
        for token in [unit::PROFILE, unit::COMPILER] {
            let index = bytes
                .windows(token.len())
                .position(|s| s == token.as_bytes())
                .unwrap();
            let mut bad = bytes.clone();
            bad[index] ^= 1;
            assert!(unit::parse(&bad).is_none());
        }
        let mut missing_leaf = bytes.clone();
        let start = bytes
            .windows(unit::PROFILE.len())
            .position(|s| s == unit::PROFILE.as_bytes())
            .unwrap();
        missing_leaf[start + unit::PROFILE.len() + 2] = 3;
        assert!(unit::parse(&missing_leaf).is_none());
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
            "{}{{if ((v_left<v_right)){{return Ok(v_left);}}return Ok((((v_left).checked_sub(v_right).ok_or(LlmlangError::ArithmeticOverflow)?)));}}",
            head(&a)
        );
        let both = format!(
            "{first}{}{{return Ok(llmlang_source_{a}(v_right,v_left)?);}}",
            head(&b)
        );
        check_output(&rows, &both).unwrap();
        for bad in [
            first,
            both.replace("v_left<v_right", "v_left>v_right"),
            both.replace("Ok(v_left)", "Ok(v_right)"),
            both.replace("checked_sub", "wrapping_sub"),
            both.replace("ArithmeticOverflow", "Other"),
            format!("#!unexpected\n{both}"),
            both[..both.len() - 1].to_owned(),
            both.replace("u8", "u64"),
            both.replace(&a, &b),
            both.replace("v_right,v_left", "v_left,v_right"),
            format!("{both} fn extra(){{}}"),
        ] {
            assert!(check_output(&rows, &bad).is_err());
        }
    }

    #[test]
    fn failure_reaps_child_and_withholds_bytes() {
        for (script, fail) in [
            ("exec sleep 10", true),
            ("exec 1>&- 2>&-; exec sleep 10", false),
            ("printf partial;exit 2", false),
            ("printf err >&2", false),
            ("exec head -c 65537 /dev/zero", false),
        ] {
            let mut child = Command::new("/bin/sh")
                .args(["-c", script])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            assert!(
                supervise(&mut child, Duration::from_millis(300), |_| if fail {
                    Err(refused())
                } else {
                    Ok(())
                })
                .is_err()
            );
            assert!(child.try_wait().unwrap().is_some());
        }
    }
}
