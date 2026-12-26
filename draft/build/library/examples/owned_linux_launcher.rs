//! Author an ordinary launcher candidate from selected SPG row data.

use llmlang_spg::canonical_ast::bootstrap_source_tokens::Profile;
use llmlang_spg::canonical_ast::owned_linux_projection::{self, Projection};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    source: String,
    projections: Vec<Projection>,
    profile: Option<Profile>,
    #[serde(default)]
    callable: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let request: Input = serde_json::from_reader(std::io::stdin().lock())?;
    let source = owned_linux_projection::author(&request.source, &request.projections)?;
    let source = match request.profile {
        Some(profile) => profile.authored(&source)?,
        None => source,
    };
    let source = if request.callable {
        llmlang_spg::canonical_ast::bootstrap_callable::authored(&source)?
    } else {
        source
    };
    println!("{source}");
    Ok(())
}
