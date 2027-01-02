use super::*;
use llmlang_spg::canonical_ast::verification_ir::terms::Obligation;
use sha2::{Digest, Sha256};

#[test]
fn workspace_scan_records_both_roles_without_altering_planned_jobs() -> Result<()> {
    let state = crate::tests::private_state_directory();
    let mut server = Server::open(state.path())?;
    let w = server.call(
        "create_package",
        json!({
            "name":"stdlib", "language_version":llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified":true
        }),
    )?;
    let id = w["workspace_id"].as_str().unwrap();
    let source = String::from("{
        let mut index: USize = 0;
        let length = slice::len(bytes);
        while index < length {
            if bytes[index] == needle { return Some(index); }
            index = index + 1;
        }
        None
    }");
    let sig = "(bytes: ByteSlice, needle: U8) -> Option<USize>";
    let request = |key: &str, body: &str, predicate: &str| {
        json!({
            "workspace_id":id, "expected_revision":0, "idempotency_key":key,
            "operations":[
                {"op":"put_contract","id":"rule","rules":[{"kind":"ensures","predicate":predicate}]},
                {"op":"put_function","id":"scan","signature":sig,"canonical_body":body,
                 "provided_contract":{"local":"rule"}},
                {"op":"put_interface","id":"api","name":"stdlib.first_byte","signature":sig,
                 "public_contract":{"local":"rule"}},
                {"op":"bind","interface":{"local":"api"},"implementation":{"local":"scan"},
                 "expected_implementation":null}
            ]
        })
    };
    let predicate = "first_byte(bytes, needle)";
    for (key, body, rule) in [
        ("skip-first", source.replace("= 0;", "= 1;"), predicate),
        (
            "bad-bound",
            source.replace("index < length", "index <= length"),
            predicate,
        ),
        ("wrong-rule", source.clone(), "false"),
    ] {
        let error = server
            .call("apply_change_set", request(key, &body, rule))
            .unwrap_err();
        assert!(matches!(
            error.code,
            "ValidationFailed" | "InvalidArguments"
        ));
    }
    let staged = server.call("apply_change_set", request("live-scan", &source, predicate))?;
    let implementation = staged["identities"]["scan"].as_str().unwrap();
    let revision = staged["revision"].as_u64().unwrap();
    let program = &server.workspace(id)?.program;
    let package = server.validate_in(program, None)?;
    let plan = || server.prepare_backend("verify", program, &package, None);
    let before = plan()?.sequence_checks;
    let report = server.inspect_workspace_scan(id, revision, implementation)?;
    assert_eq!(before, plan()?.sequence_checks);
    assert_eq!(before.len(), 2);
    assert!(report["inspection_only"] == true);
    let items = report["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_ne!(items[0]["inspection_digest"], items[1]["inspection_digest"]);
    assert_eq!(
        items[0]["canonical_obligation"],
        items[1]["canonical_obligation"]
    );
    for (item, job) in items.iter().zip(&before) {
        assert_eq!(item["check"]["kind"], job["kind"]);
        assert_eq!(item["check"]["interface_hash"], job["interface_hash"]);
        assert_eq!(item["implementation_hash"], implementation);
        assert_eq!(item["rule_hash"], job["rule_hash"]);
        assert_eq!(item["conditions"], job["conditions"]);
        assert_eq!(
            crate::boolean_certificates::key(
                &plan()?.request["package"]["manifest"],
                job["conditions"].as_str().unwrap()
            )
            .as_deref(),
            Some("abad8e8ae90819bf22af437d84d115cb6833c01f31a774b14b63079e84c0a48e")
        );
        if job["kind"] == "public_refinement" {
            assert_eq!(
                item["interface"]["interface_hash"],
                staged["identities"]["api"]
            );
            assert_eq!(item["interface"]["version_hash"], item["version_hash"]);
        }
        let bytes = item["canonical_obligation"].as_str().unwrap().as_bytes();
        let typed = Obligation::decode(bytes).unwrap();
        assert_eq!(typed.premises().len(), 1);
        assert_eq!(
            typed.violation().args.len(),
            item["phases"].as_array().unwrap().len()
        );
        assert_eq!(
            format!("{:x}", Sha256::digest(bytes)),
            "35a48508cd21ee08d138e7412329046809d59be88d9b6ea2cd278f222d9da399"
        );
        assert!(item.get("status").is_none());
        assert!(job.get("canonical_obligation").is_none());
    }
    assert!(server
        .inspect_workspace_scan(id, revision - 1, implementation)
        .is_err());
    assert!(server
        .inspect_workspace_scan(id, revision, "missing")
        .is_err());
    assert_eq!(server.workspace(id)?.revision, revision);
    Ok(())
}
