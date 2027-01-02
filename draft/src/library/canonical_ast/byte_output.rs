//! Named, capacity-checked output routines for current Linux consumers.
use super::AST_ENCODING_VERSION;
use crate::{
    named_function_text::{NamedFunctionText, TEXT_VERSION},
    Result,
};
use serde_json::{json, Value};

mod flow;

#[cfg(test)]
fn template(role: &str) -> Result<String> {
    let records: Value = serde_json::from_str(include_str!("byte_output/templates.json"))?;
    records[role]["canonicalBody"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| crate::invalid("missing bounded output template"))
}

pub(crate) fn echo_text(source: &str, paths: [syn::Path; 3]) -> Result<String> {
    flow::echo(source, paths)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Join,
    Errno,
}

impl Operation {
    pub fn prototype(self) -> &'static str {
        match self {
            Self::Join => {
                r#"(values: Sequence<ByteVec>, separator: U8, spare: USize) -> {"result":["Allocation<U8>","U8"]}"#
            }
            Self::Errno => r#"(errno: I64, dst: "&mut [U8]") -> USize"#,
        }
    }
    pub fn predicate(self) -> &'static str {
        match self {
            Self::Join => "joins_reserved_bytes(values, separator, spare)",
            Self::Errno => "writes_errno_message(errno, dst)",
        }
    }
    pub fn recognize(prototype: &str) -> Option<Self> {
        [Self::Join, Self::Errno]
            .into_iter()
            .find(|op| op.prototype() == prototype)
    }
    pub fn decode(ast: &Value) -> Option<Self> {
        match ast["body"]["kind"].as_str()? {
            "reserved_byte_join" => Some(Self::Join),
            "bounded_errno_message" => Some(Self::Errno),
            _ => None,
        }
    }
    pub fn body(self) -> Value {
        let body = match self {
            Self::Join => json!({
               "kind":"reserved_byte_join","parameters":["shared_byte_vectors","u8","usize"],
               "measure":{"initial":"spare","order":["separator_between","segment_length"],"overflow":1},
               "reservation":{"element":"u8","capacity":"measured","denied":2},
               "initialize":["separator_between","segment_bytes"],"push_failure":3,
               "return":"move_initialized_owner"
            }),
            Self::Errno => json!({
               "kind":"bounded_errno_message","parameters":["i64","exclusive_bytes"],
               "magnitude":"negate_incremented_then_add_one_unsigned",
               "scratch":{"bytes":19,"radix":10,"zero":48,"order":"least_significant_first_from_end"},
               "segments":[b"Error: Kernel(Errno(","negative_sign","scratch_suffix",b"))\n"],
               "short":"return_zero_before_store","return":"initialized_length"
            }),
        };
        json!({"encoding_version":AST_ENCODING_VERSION,"body":body})
    }
    pub fn named(self, source: &str) -> Result<NamedFunctionText> {
        let text = match self {
            Self::Join => flow::join(source)?,
            Self::Errno => flow::errno(source)?,
        };
        Ok(NamedFunctionText {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(self.prototype().into()),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        })
    }
}

#[test]
fn output_replay_preserves_local_names_and_loop_scopes() -> Result<()> {
    let join = template("join")?
        .replacen("for value in", "for part in", 1)
        .replace("slice::len(value)", "slice::len(part)")
        .replace("owner", "reserved");
    let named = Operation::Join.named(&join)?;
    assert!(named.text.contains("part") && named.text.contains("reserved"));
    assert_eq!(named.project("unused")?, Operation::Join.body());
    for changed in [
        join.replace("for &byte in value", "for &byte in part"),
        join.replace("slice::len(part)", "slice::len(values)"),
        join.replace("slice::len", "slice::size"),
    ] {
        assert!(Operation::Join.named(&changed).is_err());
    }
    let echo = template("echo")?
        .replace("output", "buffer")
        .replace("owner", "item")
        .replace("stream", "writer")
        .replace("file", "item");
    let paths = [
        syn::parse_quote!(acquire),
        syn::parse_quote!(send),
        syn::parse_quote!(combine),
    ];
    let named = echo_text(&echo, paths.clone())?;
    assert!(named.contains("buffer") && named.contains("writer"));
    for changed in [
        echo.replace("writer", "buffer"),
        echo.replace("Ok(item) => item", "Ok(item) => args"),
        echo.replace("combine(args, b' ', 1usize)", "combine(args, 1usize, b' ')"),
    ] {
        assert!(echo_text(&changed, paths.clone()).is_err());
    }
    let errno = template("errno")?.replace("prefix", "label");
    let named = Operation::Errno.named(&errno)?;
    assert!(named.text.contains("label"));
    assert_eq!(named.project("unused")?, Operation::Errno.body());
    assert!(Operation::Errno
        .named(&errno.replace("position", "dst"))
        .is_err());
    Ok(())
}

#[test]
fn output_steps_reject_changes_to_bounds_ownership_and_failure_paths() -> Result<()> {
    let join = template("join")?;
    let errno = template("errno")?;
    let echo = template("echo")?;
    for (op, source, replacements) in [
        (
            Operation::Join,
            &join,
            [
                ("capacity = spare", "capacity = 0"),
                ("maximum - capacity", "maximum + capacity"),
                ("try_values(capacity)", "try_values(spare)"),
                ("None => return Err(2u8)", "None => return Err(3u8)"),
                ("Ok(output)", "Ok(reservation)"),
            ],
        ),
        (
            Operation::Errno,
            &errno,
            [
                ("errno + 1", "errno - 1"),
                ("magnitude % 10u64", "magnitude % 9u64"),
                ("19 - start", "18 - start"),
                ("len(dst) < required", "len(dst) <= required"),
                ("&scratch[start..]", "&scratch[..start]"),
            ],
        ),
    ] {
        for (before, after) in replacements {
            let changed = source.replace(before, after);
            assert_ne!(&changed, source);
            assert!(op.named(&changed).is_err(), "{after}");
        }
    }
    let paths = [
        syn::parse_quote!(acquire),
        syn::parse_quote!(send),
        syn::parse_quote!(combine),
    ];
    for (before, after) in [
        ("1usize", "0usize"),
        ("acquire()", "other()"),
        ("return 1;", "return 0;"),
        ("prefix(&output)", "prefix(&stream)"),
        ("let mut stream", "drop(output); let mut stream"),
        ("Ok(()) => 0", "Ok(()) => 1"),
    ] {
        let changed = echo.replace(before, after);
        assert_ne!(changed, echo);
        assert!(echo_text(&changed, paths.clone()).is_err(), "{after}");
    }
    Ok(())
}
