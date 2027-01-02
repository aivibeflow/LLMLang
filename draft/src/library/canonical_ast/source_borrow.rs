//! Source-only validation for the closed length reader and exclusive
//! four-byte writer. These are call-site type checks, not provider proofs.
use super::AstEnvelope;
use crate::{invalid, named_function_text::token_guard, Result};
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pins {
    pub field: String,
    pub writer: String,
}

impl Pins {
    fn derive(member: &str) -> Result<Self> {
        static C: OnceLock<Pins> = OnceLock::new();
        static RUST: OnceLock<Pins> = OnceLock::new();
        let cache = match member {
            "c-lang" => &C,
            "rust-lang" => &RUST,
            _ => return Err(invalid("unsupported source borrow scope")),
        };
        if cache.get().is_none() {
            let [field, writer] = token_guard::source_borrow_pins(member)?;
            let _ = cache.set(Self { field, writer });
        }
        Ok(cache.get().expect("initialized member pins").clone())
    }
}

// A portable caller uses the same closed grammars as source members, with
// a portable target. Recompute both identities, including the nested scan.
fn portable() -> &'static [String; 2] {
    static MODEL: OnceLock<[String; 2]> = OnceLock::new();
    MODEL.get_or_init(|| token_guard::source_borrow_pins("").expect("portable borrow models"))
}

pub fn portable_length_field() -> &'static str {
    &portable()[0]
}

pub fn portable_operand_guard() -> &'static str {
    &portable()[1]
}

impl AstEnvelope {
    /// For a projection linked against a selected source graph only. The
    /// ordinary envelope validator and canonical encoder remain unchanged.
    pub(crate) fn validate_source_borrows(&self, member: &str) -> Result<()> {
        super::check_encoding_version(self.encoding_version)?;
        self.body.validate_borrows(Some(Pins::derive(member)?))
    }
}
