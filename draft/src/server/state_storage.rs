use crate::{
    conflict, encode_object, read_optional, validation, write_atomic, write_object, PendingCommit,
    Result, ServerError, State,
};
use rusqlite::{Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StateStore {
    #[default]
    Memory,
    /// Historical files retain their encoding. Any unified content uses Protobuf.
    File,
    Sqlite,
}

impl StateStore {
    /// Original public spelling for the file store.
    #[allow(non_upper_case_globals)]
    pub const Json: Self = Self::File;
}

pub(crate) enum Storage {
    Memory(Option<PendingCommit>),
    File(PathBuf),
    // Keep Server shareable for callers that read resources through &Server.
    Sqlite(Mutex<Connection>),
}

impl Storage {
    pub(crate) fn open(root: &Path, kind: StateStore) -> Result<Self> {
        let database = root.join("state.sqlite3");
        let has_files = root.join("state.pb").try_exists()?
            || root.join("pending.pb").try_exists()?
            || root.join("state.json").try_exists()?
            || root.join("pending.json").try_exists()?;
        if (kind != StateStore::File && has_files)
            || (kind != StateStore::Sqlite && database.try_exists()?)
        {
            return Err(conflict(
                "state directory belongs to a different state store",
            ));
        }
        match kind {
            StateStore::Memory => Ok(Self::Memory(None)),
            StateStore::File => Ok(Self::File(root.to_path_buf())),
            StateStore::Sqlite => {
                let connection = Connection::open(database)?;
                connection.execute_batch(
                    "CREATE TABLE IF NOT EXISTS server_state (
                        key TEXT PRIMARY KEY NOT NULL CHECK (key IN ('state', 'pending')),
                        payload BLOB NOT NULL
                    );",
                )?;
                Ok(Self::Sqlite(Mutex::new(connection)))
            }
        }
    }

    pub(crate) fn state(&self) -> Result<State> {
        Ok(match self {
            Self::Memory(_) => None,
            Self::File(root) => read_file(root, "state")?,
            Self::Sqlite(connection) => read_record(&*sqlite_connection(connection)?, "state")?,
        }
        .unwrap_or_default())
    }

    pub(crate) fn save_state(&self, state: &State) -> Result<()> {
        match self {
            Self::Memory(_) => Ok(()),
            Self::File(root) => save_file(root, "state", state),
            Self::Sqlite(connection) => {
                write_record(&*sqlite_connection(connection)?, "state", state)
            }
        }
    }

    pub(crate) fn has_pending(&self) -> Result<bool> {
        Ok(match self {
            Self::Memory(pending) => pending.is_some(),
            Self::File(root) => {
                root.join("pending.pb").try_exists()? || root.join("pending.json").try_exists()?
            }
            Self::Sqlite(connection) => sqlite_connection(connection)?.query_row(
                "SELECT EXISTS(SELECT 1 FROM server_state WHERE key = 'pending')",
                [],
                |row| row.get(0),
            )?,
        })
    }

    pub(crate) fn pending(&self) -> Result<Option<PendingCommit>> {
        match self {
            Self::Memory(pending) => Ok(pending.clone()),
            Self::File(root) => read_file(root, "pending"),
            Self::Sqlite(connection) => read_record(&*sqlite_connection(connection)?, "pending"),
        }
    }

    pub(crate) fn save_pending(&mut self, pending: PendingCommit) -> Result<()> {
        match self {
            Self::Memory(slot) => {
                *slot = Some(pending);
                Ok(())
            }
            Self::File(root) => save_file(root, "pending", &pending),
            Self::Sqlite(connection) => {
                write_record(&*sqlite_connection(connection)?, "pending", &pending)
            }
        }
    }

    pub(crate) fn clear_pending(&mut self) -> Result<()> {
        match self {
            Self::Memory(slot) => *slot = None,
            Self::File(root) => {
                remove_file(root, "pending.json")?;
                remove_file(root, "pending.pb")?;
            }
            Self::Sqlite(connection) => {
                sqlite_connection(connection)?
                    .execute("DELETE FROM server_state WHERE key = 'pending'", [])?;
            }
        }
        Ok(())
    }
}

/// A mixed catalog or even a single unpublished unified workspace requires
/// Protobuf. Historical-only stores retain the original reader and writer.
trait StoredRecord: Serialize + DeserializeOwned {
    fn state(&self) -> &State;
    fn unified(&self) -> bool {
        let state = self.state();
        state.snapshots.values().any(|program| program.unified)
            || state
                .workspaces
                .values()
                .any(|workspace| workspace.program.unified)
    }
}

impl StoredRecord for State {
    fn state(&self) -> &State {
        self
    }
}

impl StoredRecord for PendingCommit {
    fn state(&self) -> &State {
        &self.state
    }
}

fn remove_file(root: &Path, name: &str) -> Result<()> {
    match fs::remove_file(root.join(name)) {
        Ok(()) => fs::File::open(root)?.sync_all()?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

fn check_historical<T: StoredRecord>(record: T, protobuf_catalog: bool) -> Result<T> {
    // A historical journal cannot supersede an existing Protobuf catalog.
    // The opposite order is valid on the first unified import, which
    // installs pending.pb before state.pb.
    if protobuf_catalog || record.unified() {
        Err(conflict("unified state requires Protobuf"))
    } else {
        Ok(record)
    }
}

fn decode_record<T: StoredRecord>(bytes: &[u8]) -> Result<T> {
    let document = llmlang_spg::decode_object(bytes).map_err(validation)?;
    let record = T::deserialize(&document)?;
    // The first startup step builds the function index from these tables.
    crate::check_state_layout(record.state())?;
    // Reject fields silently discarded by serde, positional arrays in
    // place of named records, and aliases of integer report keys.
    if serde_json::to_value(&record)? != document {
        return Err(validation("noncanonical Protobuf state record"));
    }
    Ok(record)
}

fn read_file<T: StoredRecord>(root: &Path, key: &str) -> Result<Option<T>> {
    let protobuf = root.join(format!("{key}.pb"));
    if protobuf.try_exists()? {
        // The Protobuf file is authoritative from its atomic installation
        // onward, even if a process exited before retiring the old file.
        return decode_record(&fs::read(protobuf)?).map(Some);
    }
    let Some(record) = read_optional(&root.join(format!("{key}.json")))? else {
        return Ok(None);
    };
    check_historical(
        record,
        key == "pending" && root.join("state.pb").try_exists()?,
    )
    .map(Some)
}

fn save_file(root: &Path, key: &str, record: &impl StoredRecord) -> Result<()> {
    let protobuf = root.join(format!("{key}.pb"));
    let historical = format!("{key}.json");
    if record.unified() || root.join("state.pb").try_exists()? {
        write_object(&protobuf, record)?;
        remove_file(root, &historical)
    } else {
        write_atomic(&root.join(historical), record)
    }
}

fn sqlite_connection(connection: &Mutex<Connection>) -> Result<MutexGuard<'_, Connection>> {
    connection
        .lock()
        .map_err(|_| ServerError::new("IoError", "SQLite connection lock is poisoned"))
}

// Existing SQLite catalogs begin with the JSON object delimiter. A
// canonical StoredValue object starts with field 9, wire type 0. Read
// only the leading byte when checking a historical journal.
fn sqlite_protobuf_catalog(connection: &Connection) -> Result<bool> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM server_state
         WHERE key = 'state' AND substr(payload, 1, 1) != ?1)",
        [b"{".as_slice()],
        |row| row.get(0),
    )?)
}

fn read_record<T: StoredRecord>(connection: &Connection, key: &str) -> Result<Option<T>> {
    let payload: Option<Vec<u8>> = connection
        .query_row(
            "SELECT payload FROM server_state WHERE key = ?1",
            [key],
            |row| row.get(0),
        )
        .optional()?;
    payload
        .as_deref()
        .map(|bytes| {
            if bytes.first() == Some(&b'{') {
                check_historical(
                    serde_json::from_slice(bytes)?,
                    key == "pending" && sqlite_protobuf_catalog(connection)?,
                )
            } else {
                decode_record(bytes)
            }
        })
        .transpose()
}

fn write_record(connection: &Connection, key: &str, value: &impl StoredRecord) -> Result<()> {
    let bytes = if value.unified() || (key == "pending" && sqlite_protobuf_catalog(connection)?) {
        encode_object(value)?
    } else {
        serde_json::to_vec(value)?
    };
    connection.execute(
        "INSERT INTO server_state (key, payload) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET payload = excluded.payload",
        (key, bytes),
    )?;
    Ok(())
}

impl From<rusqlite::Error> for ServerError {
    fn from(error: rusqlite::Error) -> Self {
        Self::new("IoError", error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{private_state_directory, publish_unified_provider};
    use crate::Server;
    use serde_json::{json, Value};

    fn bytes(storage: &Storage, key: &str, extension: &str) -> Vec<u8> {
        match storage {
            Storage::File(root) => fs::read(root.join(format!("{key}.{extension}"))).unwrap(),
            Storage::Sqlite(connection) => connection
                .lock()
                .unwrap()
                .query_row(
                    "SELECT payload FROM server_state WHERE key = ?1",
                    [key],
                    |row| row.get(0),
                )
                .unwrap(),
            Storage::Memory(_) => unreachable!(),
        }
    }

    fn inject_historical(storage: &Storage, key: &str, value: &impl Serialize) {
        let payload = serde_json::to_vec(value).unwrap();
        match storage {
            Storage::File(root) => fs::write(root.join(format!("{key}.json")), payload).unwrap(),
            Storage::Sqlite(connection) => {
                connection
                    .lock()
                    .unwrap()
                    .execute(
                        "INSERT OR REPLACE INTO server_state (key, payload) VALUES (?1, ?2)",
                        (key, payload),
                    )
                    .unwrap();
            }
            Storage::Memory(_) => unreachable!(),
        }
    }

    fn create(server: &mut Server, name: &str, unified: bool) -> String {
        let workspace = server.call("create_package", json!({
            "name": name, "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION, "unified": unified,
        })).unwrap();
        workspace["workspace_id"].as_str().unwrap().into()
    }

    #[test]
    fn mixed_catalog_and_pending_commit_round_trip_as_protobuf() {
        for store in [StateStore::File, StateStore::Sqlite] {
            let dir = private_state_directory();
            let root = dir.path();
            let mut server = Server::open_with_store(root, store).unwrap();
            let historic = create(&mut server, "historic", false);
            let legacy = bytes(&server.storage, "state", "json");
            assert_eq!(
                serde_json::from_slice::<Value>(&legacy).unwrap(),
                serde_json::to_value(&server.state).unwrap()
            );

            // A unified draft alone switches the catalog to Protobuf.
            let draft = create(&mut server, "draft", true);
            assert!(!root.join("state.json").exists());
            let encoded = bytes(&server.storage, "state", "pb");
            assert_eq!(
                llmlang_spg::decode_object(&encoded).unwrap(),
                serde_json::to_value(&server.state).unwrap()
            );
            let report = json!({"nested": [[null, false, i64::MIN, u64::MAX], [], {}]});
            server
                .state
                .workspaces
                .get_mut(&draft)
                .unwrap()
                .reports
                .insert(u64::MAX, report.clone());
            let (key, _) = publish_unified_provider(&mut server, "active", "1", 7);
            let pending = PendingCommit {
                catalog_key: key.clone(),
                state: server.state.clone(),
            };
            let expected = serde_json::to_value(&pending).unwrap();
            server.storage.save_pending(pending).unwrap();
            let raw = bytes(&server.storage, "pending", "pb");
            assert_eq!(llmlang_spg::decode_object(&raw).unwrap(), expected);
            assert!(!root.join("pending.json").exists());
            drop(server);

            // The installed package already matches the journal, so recovery
            // must restore the exact mixed catalog and retire the journal.
            let server = Server::open_with_store(root, store).unwrap();
            assert!(!server.storage.has_pending().unwrap());
            assert!(server.state.snapshots[&key].unified);
            assert!(!server.state.workspaces[&historic].program.unified);
            let uri = format!("llmlang://workspace/{draft}/verification/{}", u64::MAX);
            assert_eq!(server.read_resource(&uri).unwrap(), report);
            assert_eq!(
                serde_json::to_value(&server.state).unwrap(),
                expected["state"]
            );
        }
    }

    #[test]
    fn historical_records_cannot_introduce_or_replace_unified_data() {
        for store in [StateStore::File, StateStore::Sqlite] {
            let dir = private_state_directory();
            let root = dir.path();
            let mut server = Server::open_with_store(root, store).unwrap();
            let historic = create(&mut server, "historic", false);
            let pending = PendingCommit {
                catalog_key: server.state.workspaces[&historic].base_snapshot.clone(),
                state: server.state.clone(),
            };
            create(&mut server, "draft", true);
            inject_historical(&server.storage, "pending", &pending);
            assert_eq!(server.storage.pending().err().unwrap().code, "Conflict");
            server.storage.clear_pending().unwrap();
            if store == StateStore::File {
                fs::remove_file(root.join("state.pb")).unwrap();
            }
            inject_historical(&server.storage, "state", &server.state);
            drop(server);
            let error = Server::open_with_store(root, store).err().unwrap();
            assert_eq!(error.code, "Conflict");
            assert!(error.message.contains("requires Protobuf"));
        }
    }

    #[test]
    fn interrupted_file_transition_never_falls_back_to_stale_json() {
        let dir = private_state_directory();
        let root = dir.path();
        let mut server = Server::open_with_store(root, StateStore::File).unwrap();
        create(&mut server, "historic", false);
        let previous = server.state.clone();
        let draft = create(&mut server, "draft", true);
        inject_historical(&server.storage, "state", &previous);
        drop(server);
        let server = Server::open_with_store(root, StateStore::File).unwrap();
        assert!(server.state.workspaces[&draft].program.unified);
        let mut incomplete = server.state.clone();
        let mut program = incomplete.workspaces[&draft].program.clone();
        program.tables.remove("functions");
        incomplete
            .snapshots
            .insert(crate::unified_key("draft"), program);
        drop(server);
        let error = Server::migrate(root, 11).unwrap_err();
        assert_eq!(error.code, "Conflict");
        for malformed in [
            encode_object(&incomplete).unwrap(),
            b"{}".to_vec(),
            encode_object(&json!([0, {}, {}])).unwrap(),
            encode_object(&json!({"sequence": 0, "snapshots": {}, "workspaces": {}, "unknown": 1}))
                .unwrap(),
        ] {
            fs::write(root.join("state.pb"), malformed).unwrap();
            for store in [StateStore::File, StateStore::Sqlite, StateStore::Memory] {
                assert!(Server::open_with_store(root, store).is_err());
            }
        }
    }
}
