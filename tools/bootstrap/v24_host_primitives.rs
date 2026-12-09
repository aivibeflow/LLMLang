// Host ABI for the frozen v24 compiler. Package selection, checking and
// emission are supplied by the independently regenerated LLMLang modules.
use std::io::{ErrorKind, Read, Write};

type I32 = i32;
type U8 = u8;
type U32 = u32;
type Usize = usize;
type LaunchArgs = Vec<Vec<u8>>;
type ExitStatus = i32;

#[derive(Debug)]
enum LlmlangError { ArithmeticOverflow, DivisionByZero, InvalidInput }

enum HostFile {
    Input(std::io::Stdin),
    Output(std::io::Stdout),
}

#[derive(Debug)]
enum HostIoError {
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

enum HostRead {
    Bytes(u64),
    Eof,
    EmptyRequest,
}

#[derive(Debug)]
struct HostWriteError {
    cause: HostIoError,
    transferred: u64,
}

type Record_b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae = HostFile;
type Record_8d4877a2a761915f823c768bbc0aec04b211a6fb56f1257baec5ca1f6b39eb8f = HostWriteError;
type Constant_1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7 = HostIoError;
type Constant_6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47 = HostRead;

fn io_error(error: std::io::Error) -> HostIoError {
    match error.kind() {
        ErrorKind::InvalidInput | ErrorKind::InvalidData => HostIoError::InvalidInput,
        ErrorKind::NotFound => HostIoError::NotFound,
        ErrorKind::AlreadyExists => HostIoError::AlreadyExists,
        ErrorKind::PermissionDenied => HostIoError::PermissionDenied,
        ErrorKind::Interrupted => HostIoError::Interrupted,
        ErrorKind::UnexpectedEof => HostIoError::UnexpectedEof,
        ErrorKind::WriteZero => HostIoError::WriteZero,
        ErrorKind::StorageFull => HostIoError::StorageFull,
        ErrorKind::Unsupported => HostIoError::Unsupported,
        _ => HostIoError::Other,
    }
}

fn llmlang_source_4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb(
) -> Result<HostFile, HostIoError> {
    Ok(HostFile::Output(std::io::stdout()))
}

fn llmlang_source_ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1(
) -> Result<HostFile, HostIoError> {
    Ok(HostFile::Input(std::io::stdin()))
}

fn llmlang_source_b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc(
    file: &mut HostFile,
    dst: &mut [u8],
) -> Result<HostRead, HostIoError> {
    let HostFile::Input(input) = file else {
        return Err(HostIoError::InvalidAccess);
    };
    if dst.is_empty() {
        return Ok(HostRead::EmptyRequest);
    }
    match input.read(dst).map_err(io_error)? {
        0 => Ok(HostRead::Eof),
        count => Ok(HostRead::Bytes(count as u64)),
    }
}

fn llmlang_source_c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504(
    file: &mut HostFile,
    src: &[u8],
) -> Result<(), HostWriteError> {
    let HostFile::Output(output) = file else {
        return Err(HostWriteError { cause: HostIoError::InvalidAccess, transferred: 0 });
    };
    let mut transferred = 0;
    while transferred < src.len() {
        match output.write(&src[transferred..]) {
            Ok(0) => return Err(HostWriteError { cause: HostIoError::WriteZero, transferred: transferred as u64 }),
            Ok(count) => transferred += count,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(HostWriteError { cause: io_error(error), transferred: transferred as u64 }),
        }
    }
    output.flush().map_err(|error| HostWriteError { cause: io_error(error), transferred: transferred as u64 })
}

fn llmlang_source_5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832<T: Clone>(
    value: &[T],
) -> Vec<T> {
    value.to_vec()
}

fn llmlang_source_729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1<T: Clone>(
    output: &mut Vec<T>,
    source: &[T],
) {
    output.extend_from_slice(source);
}
