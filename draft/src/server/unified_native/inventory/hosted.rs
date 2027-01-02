//! Link evidence for the restricted Rust hosted entry only. This never
//! supplies a foreign declaration, hardware grant or runtime effect proof.
use super::*;
use super::super::super::{dependency_upgrade::effects, publication_storage};

const LOADER: &str = "ld-linux-x86-64.so.2";
type Definitions = BTreeMap<String, BTreeMap<String, String>>;

#[derive(Default, Serialize)]
struct Link {
    needed: Vec<String>,
    providers: BTreeMap<String, String>,
    imports: BTreeMap<String, (String, String, String)>,
    optional: BTreeSet<String>,
}

fn metadata_text(path: &Path) -> Result<String> {
    let result = Command::new("readelf")
        .env("LC_ALL", "C")
        .args(["-W", "-l", "-d", "--dyn-syms", "-V"])
        .arg(path)
        .output()?;
    if !result.status.success() || !result.stderr.is_empty() {
        return Err(fail("cannot inspect hosted executable"));
    }
    String::from_utf8(result.stdout).map_err(|_| fail("invalid hosted metadata"))
}

fn bind(text: &str, link: &mut Link, defs: &Definitions) -> Result<()> {
    let mut versions = BTreeMap::new();
    let mut current = None;
    for line in text.lines() {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        match fields.as_slice() {
            [_, "Version:", "1", "File:", file, "Cnt:", _] => current = Some(*file),
            [_, "Name:", name, "Flags:", "none", "Version:", index] => {
                let file = current.ok_or_else(|| fail("missing version provider"))?;
                if versions
                    .insert(format!("({index})"), (file, *name))
                    .is_some()
                {
                    return Err(fail("duplicate hosted version index"));
                }
            }
            _ => {}
        }
    }
    for line in text.lines() {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.get(6) != Some(&"UND") {
            continue;
        }
        match fields.as_slice() {
            ["0:", _, _, "NOTYPE", "LOCAL", "DEFAULT", "UND"] => {}
            [_, _, _, "NOTYPE", "WEAK", "DEFAULT", "UND", name]
                if matches!(
                    *name,
                    "_ITM_deregisterTMCloneTable" | "_ITM_registerTMCloneTable" | "__gmon_start__"
                ) && !defs.values().any(|exports| exports.contains_key(*name)) =>
            {
                link.optional.insert(name.to_string());
            }
            [_, _, _, "FUNC", binding @ ("GLOBAL" | "WEAK"), "DEFAULT", "UND", name, index] => {
                let &(file, ver) = versions
                    .get(*index)
                    .ok_or_else(|| fail("missing hosted version"))?;
                let kind = defs
                    .get(file)
                    .and_then(|exports| exports.get(*name))
                    .ok_or_else(|| fail(format!("missing hosted definition {file}:{name}")))?;
                if !link.needed.iter().any(|s| s == file)
                    || name.split_once('@').map(|(_, v)| v) != Some(ver)
                    || !matches!(kind.as_str(), "FUNC" | "IFUNC")
                    || link
                        .imports
                        .insert(
                            name.to_string(),
                            (file.into(), binding.to_string(), kind.clone()),
                        )
                        .is_some()
                {
                    return Err(fail("incompatible hosted symbol binding"));
                }
            }
            _ => return Err(fail(format!("unsupported hosted import {line}"))),
        }
    }
    if link.imports.is_empty() {
        return Err(fail("missing hosted imports"));
    }
    Ok(())
}

pub(crate) fn digest(path: &Path, target: native::Target<'_>, optimize: bool) -> Result<String> {
    if target != native::LINUX_X86_64 {
        return Err(fail("unsupported hosted helper target"));
    }
    let before = check_bytes(path)?;
    let text = metadata_text(path)?;
    let mut link = Link::default();
    let mut interpreter = None;
    for line in text.lines() {
        if let Some(loader) = line
            .trim()
            .strip_prefix("[Requesting program interpreter: ")
            .and_then(|s| s.strip_suffix(']'))
        {
            if interpreter
                .replace(Path::new(loader).canonicalize()?)
                .is_some()
            {
                return Err(fail("duplicate hosted interpreter"));
            }
        }
        match line.split_whitespace().nth(1) {
            Some("(NEEDED)") => link.needed.push(
                line.split_once("Shared library: [")
                    .and_then(|(_, v)| v.strip_suffix(']'))
                    .ok_or_else(|| fail("invalid hosted dependency"))?
                    .into(),
            ),
            Some(
                "(RPATH)" | "(RUNPATH)" | "(FILTER)" | "(AUXILIARY)" | "(AUDIT)" | "(DEPAUDIT)",
            ) => return Err(fail("unsupported hosted loader redirection")),
            _ => {}
        }
    }
    if interpreter != Some(runtime(LOADER)?) {
        return Err(fail("wrong hosted interpreter"));
    }
    let mut defs = Definitions::new();
    let mut pending = link.needed.clone();
    pending.push(LOADER.into());
    while let Some(name) = pending.pop() {
        if defs.contains_key(&name) {
            continue;
        }
        if !matches!(name.as_str(), LOADER | "libc.so.6" | "libgcc_s.so.1") {
            return Err(fail(format!("unsupported hosted runtime {name}")));
        }
        let file = runtime(&name)?;
        let identity = check_bytes(&file)?;
        let (requirements, exports) = inspect(&file, LoadMode::Hosted)?;
        if !metadata_text(&file)?
            .lines()
            .any(|l| l.contains("(SONAME)") && l.ends_with(&format!("Library soname: [{name}]")))
            || check_bytes(&file)? != identity
        {
            return Err(fail("hosted runtime changed or has wrong SONAME"));
        }
        pending.extend(requirements.needed);
        link.providers.insert(name.clone(), identity);
        defs.insert(name, exports);
    }
    bind(&text, &mut link, &defs)?;
    if check_bytes(path)? != before {
        return Err(fail("hosted executable changed during inspection"));
    }
    Ok(format!(
        "{:x}",
        Sha256::digest(
            serde_json::to_vec(&(
                "hosted-gnu/v1",
                target,
                optimize,
                publication_storage::linux_c_compiler()?,
                effects::scalar_profile(target, &BTreeSet::new())?["configuration_digest"].clone(),
                link
            ))
            .map_err(|_| fail("invalid hosted receipt"))?
        )
    ))
}

#[test]
fn hosted_helper_version_and_kind() {
    let input = "000000: Version: 1 File: libc.so.6 Cnt: 1
    0x0010: Name: GLIBC_2.14 Flags: none Version: 13
    2: 0 0 FUNC GLOBAL DEFAULT UND memcpy@GLIBC_2.14 (13)";
    let check = |text: &str, symbol: &str, kind: &str| {
        let mut link = Link {
            needed: vec!["libc.so.6".into()],
            ..Default::default()
        };
        let defs = BTreeMap::from([(
            "libc.so.6".into(),
            BTreeMap::from([
                (symbol.into(), kind.into()),
                ("memcpy".into(), "FUNC".into()),
            ]),
        )]);
        bind(text, &mut link, &defs)?;
        Ok::<_, ServerError>(link.imports)
    };
    let sym = "memcpy@GLIBC_2.14";
    assert_eq!(check(input, sym, "IFUNC").unwrap()[sym].0, "libc.so.6");
    assert!(check(input, sym, "OBJECT").is_err());
    assert!(check(input, "memcpy@GLIBC_2.2.5", "FUNC").is_err());
    for invalid in [
        input.replace("(13)", "(11)"),
        input.replace("libc.so.6", "wrong.so"),
        input.replace("Name: GLIBC_2.14", "Name: GLIBC_2.3"),
        input.replace("@GLIBC_2.14 (13)", ""),
    ] {
        assert!(check(&invalid, sym, "FUNC").is_err());
    }
}
