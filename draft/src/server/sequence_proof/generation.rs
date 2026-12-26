//! Pure closed conditions only. Never persist a job, a boundary check,
//! a selected provider or an outcome. Package-reading generators (e.g.
//! stream dispatch) must remain outside this route.
use super::*;

#[derive(serde::Serialize)]
pub(super) enum Generator<'a> {
    ByteProgram,
    Framing,
    Traversal { name: &'a str, source: &'a str },
}

// Serialize the same inputs that generate() reads. The row includes the
// canonical body, named references, direct pins and target. A changed
// provider behind an unchanged public requirement is checked separately.
// No binding, imported obligation or verdict can populate this entry.
#[derive(serde::Serialize)]
pub(super) struct Input<'a> {
    pub version: &'a str,
    pub registry: &'a str,
    pub implementation: &'a str,
    pub row: &'a Value,
    pub signature: &'a Value,
    pub contract: &'a str,
    pub contract_row: &'a Value,
    pub rule: &'a Value,
    pub generator: Generator<'a>,
}

impl Input<'_> {
    pub(super) fn conditions(
        &self,
        cache: &crate::proof_derivations::Derivations<String>,
    ) -> Result<String> {
        crate::run_timing::measure("generator", "request sequence conditions", || {
            let key = crate::hash(&("llmlang-closed-sequence-conditions/v1", self))?;
            // get_or_restore additionally scopes disk slots by server digest.
            let wire = cache.get_or_restore(key, || {
                crate::run_timing::measure("generator", "derive sequence conditions", || {
                    self.generate()
                })
            })?;
            Ok(wire.as_ref().clone())
        })
    }

    fn generate(&self) -> Result<String> {
        let predicate = self.rule["predicate"].as_str().ok_or_else(unsupported)?;
        match self.generator {
            Generator::ByteProgram => {
                llmlang_spg::canonical_ast::byte_program::refusal::conditions(
                    &self.row["canonical_body"],
                    self.contract,
                    predicate,
                )
                .map_err(crate::validation)
            }
            Generator::Framing => framing::conditions(self.row, predicate).map_err(|_| {
                crate::validation(format!("unsupported scalar byte proof for {predicate}"))
            }),
            Generator::Traversal { name, source } => traversal(name, source),
        }
    }
}

fn traversal(name: &str, source: &str) -> Result<String> {
    Ok(match name {
            "stdlib.iter" => shared_cursor_conditions(source, "value")?,
            "stdlib.iter_mut" => mutable_cursor_conditions(source, "value")?,
            "stdlib.next" => first_event_conditions(source, "value")?,
            "stdlib.position_iter" => iterator_observation_conditions(source, "value", "predicate")?,
            "stdlib.position" => first_observation_conditions(source, "value", Observation::Callback("predicate"))?,
            "stdlib.split" => split_conditions(source, "value", "predicate")?,
            "stdlib.and_then" => r#"
                (declare-const present Bool)
                (declare-const payload Int)
                (declare-fun callback (Int) Int)
                (declare-const none Int)
                (define-fun calls () Int (ite present 1 0))
                (define-fun result () Int (ite present (callback payload) none))
                (assert (or (and present (or (distinct calls 1) (distinct result (callback payload))))
                            (and (not present) (or (distinct calls 0) (distinct result none)))))
            "#.into(),
            _ => return Err(unsupported()),
    })
}
