use crate::{conflict, read_optional, write_atomic, PendingCommit, Result, ServerError, State};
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
    Json,
    Sqlite,
}

pub(crate) enum Storage {
    Memory(Option<PendingCommit>),
    Json(PathBuf),
    // Keep Server shareable for callers that read resources through &Server.
    Sqlite(Mutex<Connection>),
}

impl Storage {
    pub(crate) fn open(root: &Path, kind: StateStore) -> Result<Self> {
        let database = root.join("state.sqlite3");
        let has_json = root.join("state.json").try_exists()?
            || root.join("pending.json").try_exists()?;
        if (kind != StateStore::Json && has_json)
            || (kind != StateStore::Sqlite && database.try_exists()?)
        {
            return Err(conflict(
                "state directory belongs to a different state store",
            ));
        }
        match kind {
            StateStore::Memory => Ok(Self::Memory(None)),
            StateStore::Json => Ok(Self::Json(root.to_path_buf())),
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
            Self::Json(root) => read_optional(&root.join("state.json"))?,
            Self::Sqlite(connection) => read_record(&*sqlite_connection(connection)?, "state")?,
        }
        .unwrap_or_default())
    }

    pub(crate) fn save_state(&self, state: &State) -> Result<()> {
        match self {
            Self::Memory(_) => Ok(()),
            Self::Json(root) => write_atomic(&root.join("state.json"), state),
            Self::Sqlite(connection) => {
                write_record(&*sqlite_connection(connection)?, "state", state)
            }
        }
    }

    pub(crate) fn has_pending(&self) -> Result<bool> {
        Ok(match self {
            Self::Memory(pending) => pending.is_some(),
            Self::Json(root) => root.join("pending.json").try_exists()?,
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
            Self::Json(root) => read_optional(&root.join("pending.json")),
            Self::Sqlite(connection) => read_record(&*sqlite_connection(connection)?, "pending"),
        }
    }

    pub(crate) fn save_pending(&mut self, pending: PendingCommit) -> Result<()> {
        match self {
            Self::Memory(slot) => {
                *slot = Some(pending);
                Ok(())
            }
            Self::Json(root) => write_atomic(&root.join("pending.json"), &pending),
            Self::Sqlite(connection) => {
                write_record(&*sqlite_connection(connection)?, "pending", &pending)
            }
        }
    }

    pub(crate) fn clear_pending(&mut self) -> Result<()> {
        match self {
            Self::Memory(slot) => *slot = None,
            Self::Json(root) => match fs::remove_file(root.join("pending.json")) {
                Ok(()) => fs::File::open(root)?.sync_all()?,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            },
            Self::Sqlite(connection) => {
                sqlite_connection(connection)?.execute("DELETE FROM server_state WHERE key = 'pending'", [])?;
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
    Ok(payload.as_deref().map(serde_json::from_slice).transpose()?)
}

fn write_record(connection: &Connection, key: &str, value: &impl Serialize) -> Result<()> {
    connection.execute(
        "INSERT INTO server_state (key, payload) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET payload = excluded.payload",
        (key, serde_json::to_vec(value)?),
    )?;
    Ok(())
}

impl From<rusqlite::Error> for ServerError {
    fn from(error: rusqlite::Error) -> Self {
        Self::new("IoError", error.to_string())
    }
}
