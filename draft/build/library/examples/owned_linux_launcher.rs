//! Author an ordinary launcher candidate from selected SPG row data.

use llmlang_spg::canonical_ast::owned_linux_projection::{self, Projection};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    source: String,
    projections: Vec<Projection>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let request: Input = serde_json::from_reader(std::io::stdin().lock())?;
    println!(
        "{}",
        owned_linux_projection::author(&request.source, &request.projections)?
    );
    Ok(())
}
