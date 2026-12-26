//! Development tests for a caller with no JSON request or SMT-LIB input.
use llmlang_server::boolean_session::{Command, Jobs, Request};

fn begin(commands: Vec<Command>, rows: usize) -> Request {
    Request::Start {
        profile: "bool-clause/v1".into(),
        evidence: "model-or-false-indices/v1".into(),
        commands: Some(commands),
        wire: None,
        rows,
    }
}

#[test]
fn assumptions_and_scope_are_in_the_identity() {
    use Command::*;
    let mut jobs = Jobs::default();
    let mut commands = vec![Declare(1), Declare(2), Assert(vec![1, 2]), Push, Assert(vec![-1])];
    commands.push(Check(vec![-2]));
    let proof = jobs.execute(begin(commands.clone(), 4)).unwrap();
    assert_eq!(proof["status"], "unsat");
    assert_eq!(proof["false_indices"].to_string(), "[0,1,2,1]");
    commands.pop();
    commands.extend([Pop, Check(vec![-2])]);
    let model = jobs.execute(begin(commands.clone(), 4)).unwrap();
    assert_eq!(model["status"], "sat");
    assert_eq!(model["model"].to_string(), "[true,false]");
    assert_ne!(model["identity"], proof["identity"]);
    let limited = jobs.execute(begin(commands, 1)).unwrap();
    assert_eq!(limited["status"], "limit");
    assert_ne!(limited["identity"], model["identity"]);
    assert!(limited.get("model").is_none());
}

#[test]
fn consuming_a_cursor_is_one_shot() {
    use Command::*;
    let mut jobs = Jobs::default();
    let commands = vec![Declare(1), Declare(2), Declare(3), Declare(4), Assert(vec![4]), Check(vec![])];
    let first = jobs.execute(begin(commands, 16)).unwrap();
    let cursor = first["cursor"].as_str().unwrap().to_string();
    let second = jobs.execute(Request::Resume { cursor: cursor.clone() }).unwrap();
    assert_eq!(second["rows"], 8);
    assert_eq!(jobs.execute(Request::Cancel { cursor }).unwrap()["status"], "stale");
    let current = second["cursor"].as_str().unwrap().to_string();
    let cancelled = jobs.execute(Request::Cancel { cursor: current.clone() }).unwrap();
    assert_eq!(cancelled["status"], "cancelled");
    assert_eq!(cancelled["identity"], first["identity"]);
    assert_eq!(jobs.execute(Request::Resume { cursor: current }).unwrap()["status"], "stale");
}
