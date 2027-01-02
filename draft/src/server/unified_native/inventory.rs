//! Read the selected provider's prerequisites without loading any provider.
//! Only content-addressed origin references can supply private dependencies.
pub(crate) mod hosted;
use super::*;
use llmlang_spg::native_candidates::NativeArtifact;
use std::{collections::BTreeSet, process::Command};

fn fail(message: impl Into<String>) -> ServerError {
    ServerError::new("BuildFailed", message.into())
}

// The existing environment record is an explicit version assertion. Never
// infer a release from a SONAME, path, ELF symbol version or import request.
pub(super) fn metadata(path: &Path, artifact: &NativeArtifact) -> Result<Option<(String, String)>> {
    let mut name = path.as_os_str().to_owned();
    name.push(".native.json");
    let file = Path::new(&name);
    match fs::symlink_metadata(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() => {}
        _ => return Err(fail("unreadable native artifact metadata")),
    }
    let bytes = fs::read(file).map_err(|e| fail(format!("cannot read native metadata: {e}")))?;
    let reported: NativeArtifact = serde_json::from_slice(&bytes)
        .map_err(|e| fail(format!("invalid native artifact metadata: {e}")))?;
    let mut expected = artifact.clone();
    expected.version = reported.version.clone();
    if reported != expected || reported.version.as_deref().is_none_or(str::is_empty) {
        return Err(fail(format!(
            "native artifact metadata does not match {}",
            path.display()
        )));
    }
    Ok(Some((
        reported.version.unwrap(),
        format!("{:x}", Sha256::digest(bytes)),
    )))
}

pub(crate) fn recheck_metadata(r: &ResolvedNativeImport) -> Result<()> {
    if !r.watches_metadata && r.metadata_sha256.is_none() {
        return Ok(());
    }
    let mut name = r.path.as_os_str().to_owned();
    name.push(".native.json");
    let path = Path::new(&name);
    let observed = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Ok(m) if m.is_file() => Some(super::super::verification_runs::file_digest(path)?),
        _ => return Err(fail("unreadable selected native metadata")),
    };
    if observed != r.metadata_sha256 {
        return Err(fail("selected native metadata changed after resolution"));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Inventory {
    root: Requirements,
    dependencies: BTreeMap<String, Dependency>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Dependency {
    identity: String,
    provenance: &'static str,
    requirements: Requirements,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
struct Requirements {
    needed: Vec<String>,
    required: BTreeMap<String, String>,
    weak: BTreeSet<String>,
}

enum LoadMode {
    Hosted,
    Dlopen,
}

fn inspect(path: &Path, mode: LoadMode) -> Result<(Requirements, BTreeMap<String, String>)> {
    let result = Command::new("readelf")
        .env("LC_ALL", "C")
        .args(["--wide", "--dynamic", "--dyn-syms"])
        .arg(path)
        .output()
        .map_err(|e| fail(format!("cannot inspect native dependency: {e}")))?;
    let text = std::str::from_utf8(&result.stdout)
        .map_err(|_| fail("invalid native dependency metadata"))?;
    if !result.status.success()
        || !result.stderr.is_empty()
        || !text.contains("Dynamic section at offset")
        || !text.contains("Symbol table '.dynsym'")
    {
        return Err(fail("missing dynamic or symbol table in native dependency"));
    }
    let mut info = Requirements::default();
    let mut exports = BTreeMap::new();
    for line in text.lines() {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        match fields.get(1).copied() {
            Some("(NEEDED)") => {
                let name = line
                    .split_once("Shared library: [")
                    .and_then(|(_, v)| v.strip_suffix(']'))
                    .ok_or_else(|| fail("invalid native dependency name"))?;
                info.needed.push(name.to_owned());
            }
            Some(
                "(RPATH)" | "(RUNPATH)" | "(FILTER)" | "(AUXILIARY)" | "(AUDIT)" | "(DEPAUDIT)",
            ) => return Err(fail("unsupported native loader search or redirection")),
            // A link probe accepts DF_1_NOOPEN. The wrapper loads both the
            // provider and its private closure via dlopen, unlike the runtimes
            // already mapped at process startup.
            Some("(FLAGS_1)") if matches!(mode, LoadMode::Dlopen) && fields.contains(&"NOOPEN") => {
                return Err(fail(format!(
                    "cannot dlopen native provider or dependency with DF_1_NOOPEN: {}",
                    path.display()
                )))
            }
            Some("(FLAGS_1)") if fields.contains(&"PIE") => {
                return Err(fail("cannot load a PIE as a shared provider"))
            }
            _ => {}
        }
        if let [index, _, _, kind, binding, visibility, section, name, ..] = fields.as_slice() {
            if !index.ends_with(':') {
                continue;
            }
            if *section == "UND" {
                if *binding == "WEAK" {
                    info.weak.insert(name.to_string());
                } else {
                    if info
                        .required
                        .insert(name.to_string(), kind.to_string())
                        .is_some()
                    {
                        return Err(fail("duplicate strong native symbol requirement"));
                    }
                }
            } else if matches!(*binding, "GLOBAL" | "WEAK")
                && matches!(*visibility, "DEFAULT" | "PROTECTED")
            {
                if let Some((plain, version)) = name.split_once("@@") {
                    exports.insert(plain.to_string(), kind.to_string());
                    exports.insert(format!("{plain}@{version}"), kind.to_string());
                } else {
                    exports.insert(name.to_string(), kind.to_string());
                }
            }
        }
    }
    Ok((info, exports))
}

// GNU libc and its interpreter already belong to this hosted target.
// Require agreement between the active host mapping and the C toolchain.
fn runtime(name: &str) -> Result<PathBuf> {
    let output = Command::new("cc")
        .env_remove("LIBRARY_PATH")
        .arg(format!("-print-file-name={name}"))
        .output()?;
    let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    if !output.status.success() || !path.is_absolute() {
        return Err(fail("unknown GNU runtime dependency"));
    }
    let path = path
        .canonicalize()
        .map_err(|_| fail("missing GNU runtime dependency"))?;
    let maps = fs::read_to_string("/proc/self/maps")?;
    if !maps
        .lines()
        .any(|line| line.split_whitespace().nth(5).map(Path::new) == Some(&path))
    {
        return Err(fail(
            "GNU runtime dependency differs from the hosted target",
        ));
    }
    Ok(path)
}

fn locate(dir: &Path, name: &str) -> Result<(PathBuf, &'static str)> {
    if matches!(name, "libc.so.6" | "ld-linux-x86-64.so.2") {
        return Ok((runtime(name)?, "gnu_runtime"));
    }
    let id = name
        .strip_prefix("$ORIGIN/libllmlang_native_")
        .and_then(|s| s.strip_suffix(".so"))
        .filter(|s| s.len() == 64 && s.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')))
        .ok_or_else(|| fail(format!("unresolved native loader selection {name}")))?;
    Ok((dir.join(shared_filename(id)), "staged"))
}

fn check_bytes(path: &Path) -> Result<String> {
    let bytes = fs::read(path)
        .map_err(|e| fail(format!("missing native dependency {}: {e}", path.display())))?;
    if !linux_shared_header(&bytes) {
        return Err(fail(
            "native dependency requires x86-64 ELF64 shared object with Linux-compatible OS ABI",
        ));
    }
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

pub(super) fn discover(path: &Path, identity: &str) -> Result<Inventory> {
    let dir = path
        .parent()
        .ok_or_else(|| fail("missing native provider directory"))?;
    if check_bytes(path)? != identity {
        return Err(fail("native provider changed during discovery"));
    }
    let (root, _) = inspect(path, LoadMode::Dlopen)?;
    let mut pending = root.needed.clone();
    let mut dependencies = BTreeMap::new();
    let mut definitions = BTreeMap::new();
    while let Some(name) = pending.pop() {
        if dependencies.contains_key(&name) {
            continue;
        }
        let (file, provenance) = locate(dir, &name)?;
        let identity = check_bytes(&file)?;
        if provenance == "staged" && name != format!("$ORIGIN/{}", shared_filename(&identity)) {
            return Err(fail("native dependency content differs from selected name"));
        }
        let mode = if provenance == "staged" {
            LoadMode::Dlopen
        } else {
            LoadMode::Hosted
        };
        let (requirements, exports) = inspect(&file, mode)?;
        pending.extend(requirements.needed.iter().cloned());
        definitions.insert(name.clone(), exports);
        dependencies.insert(
            name,
            Dependency {
                identity,
                provenance,
                requirements,
            },
        );
    }
    // Never let the probe executable or a sibling silently satisfy a
    // strong requirement outside this object's own declared closure.
    for req in std::iter::once(&root).chain(dependencies.values().map(|d| &d.requirements)) {
        let mut todo = req.needed.clone();
        let mut reachable = BTreeSet::new();
        while let Some(key) = todo.pop() {
            if reachable.insert(key.clone()) {
                todo.extend(dependencies[&key].requirements.needed.iter().cloned());
            }
        }
        for (name, kind) in &req.required {
            let mut providers = reachable
                .iter()
                .filter_map(|key| definitions[key].get(name).map(|actual| (key, actual)));
            let Some((key, actual)) = providers.next() else {
                return Err(fail(format!(
                    "cannot link staged shared native artifact: missing requirement {name}"
                )));
            };
            // A private dependency supplies ordinary functions only. Data,
            // IFUNC dispatch and untyped imports need a separate boundary.
            if providers.next().is_some()
                || actual != kind
                || (dependencies[key].provenance == "staged" && kind != "FUNC")
            {
                return Err(fail(format!("cannot link staged shared native artifact: incompatible or ambiguous requirement {name}")));
            }
        }
    }
    Ok(Inventory { root, dependencies })
}

impl Inventory {
    pub(super) fn stage(&self, source: &Path, directory: &Path) -> Result<Vec<PathBuf>> {
        let mut staged = Vec::new();
        for (name, dep) in &self.dependencies {
            let (path, origin) = locate(source.parent().unwrap(), name)?;
            if origin != dep.provenance || check_bytes(&path)? != dep.identity {
                return Err(fail("native dependency changed after selection"));
            }
            if origin == "staged" {
                let copy = directory.join(shared_filename(&dep.identity));
                if !copy.exists() {
                    fs::copy(path, &copy)?;
                }
                if check_bytes(&copy)? != dep.identity {
                    return Err(fail("staged native dependency changed"));
                }
                staged.push(copy);
            }
        }
        Ok(staged)
    }
}
