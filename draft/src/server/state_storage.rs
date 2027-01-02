use crate::{conflict, encode_object, validation, PendingCommit, Result, ServerError, State};
use rusqlite::{Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StateStore {
    #[default]
    Memory,
    Sqlite,
}

impl StateStore {
    pub(crate) fn check_available(self) -> Result<()> {
        match self {
            Self::Memory => Ok(()),
            Self::Sqlite => Err(ServerError::new("UnsupportedStateStore", "SQLite state storage is disabled")),
        }
    }
}

pub(crate) enum Storage {
    Memory(Option<PendingCommit>),
    // Keep Server shareable for callers that read resources through &Server.
    Sqlite(Mutex<Connection>),
}

impl Storage {
    pub(crate) fn open(root: &Path, kind: StateStore) -> Result<Self> {
        kind.check_available()?;
        let database = root.join("state.sqlite3");
        let has_files = root.join("state.pb").try_exists()?
            || root.join("pending.pb").try_exists()?
            || root.join("state.json").try_exists()?
            || root.join("pending.json").try_exists()?;
        if has_files || (kind != StateStore::Sqlite && database.try_exists()?) {
            return Err(conflict(
                "state directory belongs to a different state store",
            ));
        }
        match kind {
            StateStore::Memory => Ok(Self::Memory(None)),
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
            Self::Sqlite(connection) => read_record(&*sqlite_connection(connection)?, "state")?,
        }
        .unwrap_or_default())
    }

    pub(crate) fn save_state(&self, state: &State) -> Result<()> {
        match self {
            Self::Memory(_) => Ok(()),
            Self::Sqlite(connection) => {
                write_record(&*sqlite_connection(connection)?, "state", state)
            }
        }
    }

    pub(crate) fn has_pending(&self) -> Result<bool> {
        Ok(match self {
            Self::Memory(pending) => pending.is_some(),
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
            Self::Sqlite(connection) => read_record(&*sqlite_connection(connection)?, "pending"),
        }
    }

    pub(crate) fn save_pending(&mut self, pending: PendingCommit) -> Result<()> {
        match self {
            Self::Memory(slot) => {
                *slot = Some(pending);
                Ok(())
            }
            Self::Sqlite(connection) => {
                write_record(&*sqlite_connection(connection)?, "pending", &pending)
            }
        }
    }

    pub(crate) fn clear_pending(&mut self) -> Result<()> {
        match self {
            Self::Memory(slot) => *slot = None,
            Self::Sqlite(connection) => {
                sqlite_connection(connection)?
                    .execute("DELETE FROM server_state WHERE key = 'pending'", [])?;
            }
        }
        Ok(())
    }
}

fn sqlite_connection(connection: &Mutex<Connection>) -> Result<MutexGuard<'_, Connection>> {
    connection
        .lock()
        .map_err(|_| ServerError::new("IoError", "SQLite connection lock is poisoned"))
}

fn read_record<T: DeserializeOwned>(connection: &Connection, key: &str) -> Result<Option<T>> {
    let payload: Option<Vec<u8>> = connection
        .query_row(
            "SELECT payload FROM server_state WHERE key = ?1",
            [key],
            |row| row.get(0),
        )
        .optional()?;
    payload
        .map(|bytes| {
            let record = llmlang_spg::decode_object(&bytes).map_err(validation)?;
            serde_json::from_value(record).map_err(validation)
        })
        .transpose()
}

fn write_record(connection: &Connection, key: &str, value: &impl Serialize) -> Result<()> {
    connection.execute(
        "INSERT INTO server_state (key, payload) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET payload = excluded.payload",
        (key, encode_object(value)?),
    )?;
    Ok(())
}

impl From<rusqlite::Error> for ServerError {
    fn from(error: rusqlite::Error) -> Self {
        Self::new("IoError", error.to_string())
    }
}
