//! Process-local Linux cdylib actions. Opt in only with a fixed toolchain,
//! sysroot and link environment for the entire daemon lifetime.
use super::{run_build_tool, Command, Digest, Path, Result, Sha256};
use crate::run_timing::measure;
use std::{collections::VecDeque, fs, sync::Mutex};

const MAX_BYTES: u64 = 16 * 1024 * 1024;
type Entry = ([u8; 32], Vec<u8>, fs::Permissions);
static ACTIONS: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());

fn field(hash: &mut Sha256, bytes: &[u8]) {
    hash.update((bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

fn identity(
    compiler: &Command, directory: &Path, libraries: &[String], root: &Path, source: &Path,
) -> Result<[u8; 32]> {
    let mut hash = Sha256::new();
    field(&mut hash, b"linux-cdylib-v1");
    field(&mut hash, root.as_os_str().as_encoded_bytes());
    field(&mut hash, compiler.get_program().as_encoded_bytes());
    let args: Vec<_> = compiler.get_args().collect();
    hash.update((args.len() as u64).to_le_bytes());
    for arg in args {
        // Only the server-created -L staging path varies across builds.
        field(&mut hash, if arg == directory.as_os_str() { b"" } else { arg.as_encoded_bytes() });
    }
    field(&mut hash, &fs::read(source)?);
    for name in libraries {
        field(&mut hash, name.as_bytes());
        field(&mut hash, &fs::read(directory.join(format!("lib{name}.a")))?);
    }
    Ok(hash.finalize().into())
}

pub(super) fn compile(
    compiler: &mut Command, directory: &Path, libraries: &[String], root: &Path,
    source: &Path, artifact: &Path,
) -> Result<()> {
    let key = measure("native-action", "key", || {
        identity(compiler, directory, libraries, root, source)
    })?;
    let fingerprint = key.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    let cached = {
        let entries = ACTIONS.lock().unwrap_or_else(|e| e.into_inner());
        entries.iter().find(|entry| entry.0 == key).map(|entry| (entry.1.clone(), entry.2.clone()))
    };
    if let Some((bytes, permissions)) = cached {
        return measure("native-action", &format!("hit/{fingerprint}"), || {
            fs::write(artifact, bytes)?;
            fs::set_permissions(artifact, permissions)?;
            Ok(())
        });
    }
    measure("native-action", &format!("miss/{fingerprint}"), || {
        // Absolute temporary paths survive in panic locations even without
        // debuginfo. rustc already runs in the staging directory.
        run_build_tool(compiler.arg("-o").arg(artifact).arg("package.rs"))?;
        let metadata = fs::metadata(artifact)?;
        if (1..=MAX_BYTES).contains(&metadata.len()) {
            let bytes = fs::read(artifact)?;
            let mut entries = ACTIONS.lock().unwrap_or_else(|e| e.into_inner());
            if !entries.iter().any(|entry| entry.0 == key) {
                if entries.len() == 2 {
                    entries.pop_front();
                }
                entries.push_back((key, bytes, metadata.permissions()));
            }
        }
        Ok(())
    })
}
