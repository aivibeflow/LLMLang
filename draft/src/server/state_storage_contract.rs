// Storage has one snapshot and one independent replaceable journal.
// The caller orders these writes. There is no multi-record commit API.
fn storage_contract(store: StateStore) {
    let dir = private_state_directory();
    let root = dir.path();
    let mut server = Server::open_with_store(root, store).unwrap();
    assert!(server.storage.state().unwrap() == State::default());
    check_journal(&server.storage, None);
    server.storage.clear_pending().unwrap();

    let id = create(&mut server, "contract", true);
    let before = server.state.clone();
    let mut after = before.clone();
    after.sequence += 1;
    let reports = &mut after.workspaces.get_mut(&id).unwrap().reports;
    reports.insert(10, json!({"items":[3, null, 1, 3, false, "α"]}));
    reports.insert(2, json!([i64::MIN, u64::MAX, [], {}]));
    let journal = |state: &State| PendingCommit {
        catalog_key: crate::unified_key("contract"),
        state: state.clone(),
    };
    // Only the storage layer sees these records. They do not authorize
    // publishing the workspace or recovering it as a committed package.
    server.storage.save_pending(journal(&before)).unwrap();
    check_journal(&server.storage, Some(&journal(&before)));
    server.storage.save_pending(journal(&after)).unwrap();
    check_journal(&server.storage, Some(&journal(&after)));
    assert!(server.state == before);

    if store == StateStore::Memory {
        server.store(after.clone()).unwrap();
        assert!(server.state == after);
        check_journal(&server.storage, Some(&journal(&after)));
        server.storage.clear_pending().unwrap();
        server.storage.clear_pending().unwrap();
        check_journal(&server.storage, None);
        server.storage.save_pending(journal(&before)).unwrap();
        drop(server);
        let fresh = Server::open_with_store(root, store).unwrap();
        assert!(fresh.state == State::default());
        check_journal(&fresh.storage, None);
        return;
    }

    drop(server);
    let reopen = || Storage::open(root, store).unwrap();
    let mut db = reopen();
    assert!(db.state().unwrap() == before);
    check_journal(&db, Some(&journal(&after)));
    assert_eq!(bytes(&db, "state", "pb"), encode_object(&before).unwrap());
    assert_eq!(bytes(&db, "pending", "pb"), encode_object(&journal(&after)).unwrap());
    for other in [StateStore::Memory, StateStore::File, StateStore::Sqlite] {
        if other != store {
            assert_eq!(Storage::open(root, other).err().unwrap().code, "Conflict");
        }
    }

    // An unencodable replacement must leave BOTH prior records readable.
    let mut invalid = after.clone();
    let deep = (0..100).fold(Value::Null, |v, _| Value::Array(vec![v]));
    invalid.workspaces.get_mut(&id).unwrap().reports.insert(3, deep);
    assert!(db.save_state(&invalid).is_err());
    assert!(db.save_pending(journal(&invalid)).is_err());
    drop(db);
    let mut db = reopen();
    assert!(db.state().unwrap() == before);
    check_journal(&db, Some(&journal(&after)));

    match &db {
        Storage::File(_) => {
            // Atomic replacement leaves an existing reader on the old inode.
            use std::io::Read;
            let mut reader = fs::File::open(root.join("state.pb")).unwrap();
            db.save_state(&after).unwrap();
            let mut previous = Vec::new();
            reader.read_to_end(&mut previous).unwrap();
            assert_eq!(previous, encode_object(&before).unwrap());
            // Interrupted retirement must neither win over PB nor reappear
            // when the pending record is cleared.
            inject_historical(&db, "pending", &journal(&State::default()));
        }
        Storage::Sqlite(connection) => {
            // Abort after a row change, while the statement can roll back.
            connection.lock().unwrap().execute_batch(
                "CREATE TEMP TRIGGER reject_update AFTER UPDATE ON server_state
                 BEGIN SELECT RAISE(ABORT, 'test rollback'); END;
                 CREATE TEMP TRIGGER reject_delete AFTER DELETE ON server_state
                 BEGIN SELECT RAISE(ABORT, 'test rollback'); END;",
            ).unwrap();
            assert_eq!(db.save_state(&after).unwrap_err().code, "IoError");
            assert_eq!(db.save_pending(journal(&before)).unwrap_err().code, "IoError");
            assert_eq!(db.clear_pending().unwrap_err().code, "IoError");
            drop(db);
            db = reopen();
            assert!(db.state().unwrap() == before);
            check_journal(&db, Some(&journal(&after)));
            db.save_state(&after).unwrap();
        }
        Storage::Memory(_) => unreachable!(),
    }
    drop(db);
    let mut db = reopen();
    assert!(db.state().unwrap() == after);
    check_journal(&db, Some(&journal(&after)));
    db.clear_pending().unwrap();
    db.clear_pending().unwrap();
    drop(db);
    let mut db = reopen();
    assert!(db.state().unwrap() == after);
    check_journal(&db, None);
    if store == StateStore::File {
        assert!(!root.join("pending.json").exists());
        assert!(!root.join("pending.pb").exists());
    }

    // A malformed record is present, not an empty or missing record.
    db.save_pending(journal(&before)).unwrap();
    for key in ["pending", "state"] {
        let mut truncated = bytes(&db, key, "pb");
        truncated.pop().unwrap();
        match &db {
            Storage::File(_) => fs::write(root.join(format!("{key}.pb")), &truncated).unwrap(),
            Storage::Sqlite(connection) => {
                assert_eq!(connection.lock().unwrap().execute(
                    "UPDATE server_state SET payload = ?1 WHERE key = ?2",
                    rusqlite::params![&truncated, key],
                ).unwrap(), 1);
            }
            Storage::Memory(_) => unreachable!(),
        }
        drop(db);
        db = reopen();
        assert!(db.has_pending().unwrap());
        if key == "pending" {
            assert!(db.pending().is_err());
            assert!(db.state().unwrap() == after);
            assert_eq!(bytes(&db, key, "pb"), truncated);
            db.save_pending(journal(&before)).unwrap();
        } else {
            assert!(db.state().is_err());
            check_journal(&db, Some(&journal(&before)));
            assert_eq!(bytes(&db, key, "pb"), truncated);
        }
    }
}

fn check_journal(db: &Storage, expected: Option<&PendingCommit>) {
    assert_eq!(db.has_pending().unwrap(), expected.is_some());
    let actual = db.pending().unwrap();
    assert_eq!(actual.as_ref().map(|p| &p.catalog_key), expected.map(|p| &p.catalog_key));
    assert!(actual.as_ref().map(|p| &p.state) == expected.map(|p| &p.state));
}

#[test]
fn memory_storage_contract() {
    storage_contract(StateStore::Memory);
}

#[test]
fn file_storage_contract() {
    storage_contract(StateStore::File);
}

#[test]
fn sqlite_storage_contract() {
    storage_contract(StateStore::Sqlite);
}
