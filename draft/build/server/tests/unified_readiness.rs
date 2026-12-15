//! Exercise the library as linked by the daemon, without unit-test configuration.
use llmlang_server::Server;
use serde_json::json;

#[test]
fn public_authoring_requires_an_adopted_edition_and_a_ready_profile() {
    let dir = tempfile::tempdir().unwrap();
    let mut server = Server::open(&dir.path().join("state")).unwrap();
    let create =
        |edition: &str| json!({"name":"probe", "language_version":edition, "unified":true});
    let wrong = server.call(
        "create_package",
        create(llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION),
    );
    assert_eq!(wrong.unwrap_err().code, "UnsupportedProfile");
    let result = server.call(
        "create_package",
        create(llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION),
    );
    if cfg!(feature = "unified-conformance") {
        result.unwrap();
    } else {
        let refusal = result.unwrap_err();
        assert_eq!(refusal.code, "UnsupportedProfile");
        assert!(refusal.message.contains("AG-3"));
    }
    server
        .call(
            "create_package",
            json!({
                "name":"legacy", "language_version":llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            }),
        )
        .unwrap();
}
