// Public value types shared by the synchronous I/O implementations.
pub type Path = [u8];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileAccess {
    ReadOnly,
    WriteOnly,
    ReadWrite,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileCreation {
    OpenExisting,
    OpenOrCreate,
    CreateNew,
}

pub struct OpenOptions {
    pub access: FileAccess,
    pub creation: FileCreation,
    pub truncate: bool,
    pub append: bool,
}

#[derive(Debug, Eq, PartialEq)]
pub enum ReadOutcome {
    Bytes(u64),
    Eof,
    EmptyRequest,
}

pub enum SeekFrom {
    Start(u64),
    Current(i64),
    End(i64),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IoError {
    InvalidInput,
    InvalidAccess,
    NotFound,
    AlreadyExists,
    PermissionDenied,
    NotRegularFile,
    Interrupted,
    UnexpectedEof,
    WriteZero,
    StorageFull,
    Unsupported,
    Other,
}

#[derive(Debug, Eq, PartialEq)]
pub struct TransferError {
    pub cause: IoError,
    pub transferred: u64,
}
