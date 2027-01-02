//! Exact selection of ordinary source targets.

use crate::{invalid, structure, Result};

/// Identifies a source family, independently of the eventual execution ABI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceTarget {
    C,
    Rust,
    JavaScript,
}

impl SourceTarget {
    pub fn parse(arch: &str, os: &str) -> Result<Self> {
        if !arch.is_empty() {
            return Err(invalid("source emission requires empty arch"));
        }
        match os {
            "c-lang" => Ok(Self::C),
            "rust-lang" => Ok(Self::Rust),
            "js-lang" => Ok(Self::JavaScript),
            _ => Err(invalid("unregistered source emission OS")),
        }
    }

    pub fn pair(self) -> (&'static str, &'static str) {
        (
            "",
            match self {
                Self::C => "c-lang",
                Self::Rust => "rust-lang",
                Self::JavaScript => "js-lang",
            },
        )
    }

    /// Query exact source scope first, then portable scope only. The lookup
    /// must use exact keys, as for the ordinary structure selector.
    pub fn select<T>(
        self,
        lookup: impl FnMut(&str, &str) -> Result<Option<T>>,
    ) -> Result<Option<T>> {
        structure::select_target(self.pair(), lookup)
    }
}
