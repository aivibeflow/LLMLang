//! A complete immutable branch constructs exactly one value at each
//! declared component path. A shared guard joins corresponding fields.
//! Compare the entire per-path premise before merging two proof jobs.
use super::*;
use llmlang_spg::named_function_text::parent_record::Test;

type Fields = BTreeMap<String, Value>;

fn join(test: &Test, yes: Fields, mut no: Fields) -> Result<Fields> {
    if yes.len() != no.len() {
        return Err(validation("conditional component arity differs"));
    }
    yes.into_iter()
        .map(|(name, first)| {
            let other = no
                .remove(&name)
                .ok_or_else(|| validation("missing conditional component field"))?;
            Ok((name, json!([test, first, other])))
        })
        .collect()
}

impl Plan<'_> {
    pub(super) fn choice(
        &mut self,
        test: &Test,
        yes: &Initializer,
        no: &Initializer,
        pin: &str,
        layout: &str,
        path: &mut Vec<String>,
        parameters: &[String],
    ) -> Result<Fields> {
        let start = self.jobs.len();
        let a = self.construct(yes, pin, layout, path, Some(parameters))?;
        let first = self.jobs.split_off(start);
        let b = self.construct(no, pin, layout, path, Some(parameters))?;
        let second = self.jobs.split_off(start);
        if first.len() != second.len() {
            return Err(validation("different component invariant counts"));
        }
        for (mut left, mut right) in first.into_iter().zip(second) {
            let x = serde_json::from_value(left["construction"]["fields"].take())?;
            let y = serde_json::from_value(right["construction"]["fields"].take())?;
            if left != right {
                return Err(validation(
                    "conditional component layout, path or contract changed",
                ));
            }
            left["construction"]["fields"] = json!(join(test, x, y)?);
            self.jobs.push(left);
        }
        join(test, a, b)
    }
}
