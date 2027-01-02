//! Operator-approved proof inputs. These records identify implementations,
//! while language declarations are independent of providers and targets.
use std::{io::Read, path::Path, sync::OnceLock};

pub(super) struct Review {
    pub contracts: String,
}

fn load(dir: &Path) -> Result<Review, String> {
    if !dir.is_absolute() {
        return Err("primitive review requires an absolute directory".into());
    }
    let path = dir.join("primitive_contracts.json");
    if !path.is_file() {
        return Err("missing primitive contracts".into());
    }
    let mut contracts = String::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(4_194_305).read_to_string(&mut contracts))
        .map_err(|err| err.to_string())?;
    if contracts.len() > 4_194_304 {
        return Err("oversized review input".into());
    }
    Ok(Review { contracts })
}

pub(super) fn selected() -> Result<Option<&'static Review>, String> {
    static REVIEW: OnceLock<Result<Option<Review>, String>> = OnceLock::new();
    REVIEW
        .get_or_init(|| {
            std::env::var_os("LLMLANG_PRIMITIVE_REVIEW")
                .map(|dir| load(Path::new(&dir)))
                .transpose()
        })
        .as_ref()
        .map(Option::as_ref)
        .map_err(Clone::clone)
}
