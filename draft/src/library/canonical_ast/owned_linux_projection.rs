//! Source-range lowering for a compiler-owned Linux row projector.

use super::{command_rewrite, row_projector};
use crate::{invalid, named_function_text::NamedFunctionText, Result};
use quote::ToTokens;
use serde::{Deserialize, Serialize};
use std::ops::Range;
use syn::{parse_quote, Expr, ExprIf, Lit, LitByteStr, Stmt};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projection {
    pub frame: Vec<u8>,
    pub links: Vec<u8>,
    pub vectors: Vec<u8>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Part {
    Source(Range<usize>),
    Syntax(Vec<u8>),
}

impl Part {
    fn len(&self) -> usize {
        match self {
            Self::Source(range) => range.len(),
            Self::Syntax(bytes) => bytes.len(),
        }
    }
}

fn capacity(parts: &[Part]) -> Result<usize> {
    parts.iter().try_fold(0_usize, |length, part| {
        length
            .checked_add(part.len())
            .filter(|size| *size <= crate::MAX_RECORD)
            .ok_or_else(|| invalid("owned Linux projection exceeds its output bound"))
    })
}

fn hash_text(bytes: &[u8]) -> Result<&str> {
    std::str::from_utf8(bytes)
        .ok()
        .filter(|value| crate::check_hash(value).is_ok())
        .ok_or_else(|| invalid("invalid owned Linux row pin"))
}

fn quoted_ranges(source: &str) -> Vec<Range<usize>> {
    let source = source.as_bytes();
    let mut quoted = Vec::new();
    let mut at = 0;
    while at < source.len() {
        let mark = source[at];
        let start = at;
        at += 1;
        if mark != b'"' && mark != b'\'' {
            continue;
        }
        while at < source.len() {
            let byte = source[at];
            at += 1;
            if byte == mark {
                break;
            }
            if byte == b'\\' && at < source.len() {
                at += 1;
            }
        }
        quoted.push(start..at);
    }
    quoted
}

/// Supported frame encodings describe the source transformation only.
/// The implementation field identifies the subject independently of its exports.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Form {
    Row,
    MultiCommand,
}

impl Projection {
    pub fn fields(&self) -> Result<[Range<usize>; 8]> {
        if self.frame.len() as u64 >= super::bootstrap_launcher::LARGE_COMMAND_WINDOW {
            return Err(invalid(
                "owned Linux projection frame exceeds its receive bound",
            ));
        }
        let mut cursor = 0_usize;
        let mut fields = Vec::with_capacity(8);
        for _ in 0..8 {
            let size = self
                .frame
                .get(cursor..)
                .and_then(|tail| tail.get(..4))
                .and_then(|bytes| bytes.try_into().ok())
                .map(u32::from_le_bytes)
                .ok_or_else(|| invalid("truncated owned Linux row field size"))?
                as usize;
            cursor += 4;
            let end = cursor
                .checked_add(size)
                .filter(|end| *end <= self.frame.len())
                .ok_or_else(|| invalid("truncated owned Linux row field"))?;
            fields.push(cursor..end);
            cursor = end;
        }
        if cursor != self.frame.len() {
            return Err(invalid("trailing owned Linux row fields"));
        }
        Ok(fields.try_into().expect("eight named row fields"))
    }

    pub(super) fn form(&self) -> Result<Form> {
        let fields = self.fields()?;
        match self.frame[fields[7].clone()].as_ref() {
            source if source == row_projector::SIGNATURE.as_bytes() => {
                Ok(Form::Row)
            }
            source if source == command_rewrite::MULTI_SIGNATURE.as_bytes() => {
                Ok(Form::MultiCommand)
            }
            _ => Err(invalid("unsupported owned Linux signature")),
        }
    }

    /// The source itself supplies the body; only type, ABI and call spelling
    /// changes are inserted by the projection.
    fn parts(&self) -> Result<Vec<Part>> {
        let fields = self.fields()?;
        let field = |i: usize| &self.frame[fields[i].clone()];
        let pin = hash_text(field(0))?;
        hash_text(field(2))?;
        hash_text(field(3))?;
        if field(4) != b"x86_64"
            || field(5) != b"linux"
            || field(6) != field(3)
            || self.links.len() != 128
            || self.vectors.len() != 128
        {
            return Err(invalid(
                "wrong owned Linux row scope, signature or providers",
            ));
        }
        for pin in self.links.chunks_exact(64) {
            hash_text(pin)?;
        }
        let clone = format!(
            "llmlang_source_{} :: < u8 >",
            hash_text(&self.vectors[..64])?
        );
        let append = format!(
            "llmlang_source_{} :: < u8 >",
            hash_text(&self.vectors[64..])?
        );
        let source = std::str::from_utf8(field(1))
            .map_err(|_| invalid("invalid owned Linux source UTF-8"))?;
        let named = NamedFunctionText::from_source_tokens(
            source
                .parse()
                .map_err(|_| invalid("invalid owned Linux named row"))?,
        )?;
        if named.text != source {
            return Err(invalid("noncanonical owned Linux named row"));
        }
        let form = self.form()?;
        let [copy_path, append_path] = named.projection_vector_paths()?;
        let quoted = quoted_ranges(source);
        let mut edits = Vec::new();
        let mut replace = |needle: &str, with: &str, expected: usize| -> Result<()> {
            let mut count = 0;
            for (offset, _) in source.match_indices(needle) {
                if quoted.iter().any(|range| range.contains(&offset)) {
                    continue;
                }
                edits.push((offset, needle.len(), with.as_bytes().to_vec()));
                count += 1;
            }
            if count != expected {
                return Err(invalid(format!(
                    "owned Linux row requires {expected} occurrences of {needle}"
                )));
            }
            Ok(())
        };
        let prototype = if form == Form::MultiCommand {
            if !named.is_command_rewrite() {
                return Err(invalid("owned Linux source is not a command rewriter"));
            }
            replace(
                &format!("return {copy_path} (b\"\")"),
                &format!("return Ok ({clone} (b\"\"))"),
                8,
            )?;
            replace(
                &format!("let mut output = {copy_path}"),
                &format!("let mut output = {clone}"),
                1,
            )?;
            replace(
                &format!("{append_path} (output"),
                &format!("{append} (& mut output"),
                9,
            )?;
            replace("slice :: len (input)", "(input) . len ()", 1)?;
            replace(
                "slice :: len (& operands [..])",
                "(& operands [..]) . len ()",
                1,
            )?;
            replace("slice :: len (prefix)", "(prefix) . len ()", 1)?;
            replace(" : USize ", " : usize ", 6)?;
            replace("; output }", "; Ok (output) }", 1)?;
            "(input : & [u8] , source_signature : & [u8] , implementation : & [u8] , signature : & [u8] , links : & [u8] , full : bool)"
        } else {
            let calls = named
                .row_projector_calls()?
                .ok_or_else(|| invalid("owned Linux source is not a row projector"))?;
            replace(
            "{ let length = slice :: len (input)",
            "{ let (input , implementation , contract , signature , source_mode , links) = (input , implementation , contract , signature , source_mode , links) ; let length = input . len () as u64",
            1,
        )?;
            replace("[0 as USize ;", "[0_usize ;", 2)?;
            replace("let mut offset : USize = 0", "let mut offset = 0_u64", 1)?;
            replace("let mut field : USize = 0", "let mut field = 0_usize", 1)?;
            replace(
                "field == 0 || field == 2 || field == 3 || field == 6",
                "matches ! (field , 0 | 2 | 3 | 6)",
                1,
            )?;
            replace("let mut byte = offset", "let mut byte = offset as usize", 1)?;
            replace("while byte < end", "while byte < end as usize", 1)?;
            replace(
                "starts [field] = offset",
                "starts [field] = offset as usize",
                1,
            )?;
            replace("ends [field] = end", "ends [field] = end as usize", 1)?;
            replace("slice :: len (links)", "links . len ()", 1)?;
            replace(
                &format!("return {copy_path} (b\"\")"),
                &format!("return Ok ({clone} (b\"\"))"),
                10,
            )?;
            replace(
                &format!("let mut frame = {copy_path}"),
                &format!("let mut frame = {clone}"),
                1,
            )?;
            replace(
                &format!("{append_path} (frame ,"),
                &format!("{append} (& mut frame ,"),
                5,
            )?;
            replace("; frame }", "; Ok (frame) }", 1)?;
            for (index, call) in calls.iter().enumerate() {
                let prefix = format!(
                    "call (\"{}\" , \"{}\" , ",
                    call.impl_hash, call.required_contract_hash
                );
                let name = format!("llmlang_source_{}", call.impl_hash);
                match index {
                    0 => replace(
                        &format!("{prefix}input , offset)"),
                        &format!("{name} (input , offset) ?"),
                        1,
                    )?,
                    7 => replace(
                        &format!("{prefix}body , & mut operands [..])"),
                        &format!("{name} (body , & mut operands [..]) ?"),
                        1,
                    )?,
                    _ => replace(&prefix, &format!("{name} ("), 1)?,
                }
            }
            "(input : & [u8] , implementation : & [u8] , contract : & [u8] , signature : & [u8] , source_mode : u8 , links : & [u8])"
        };
        edits.sort_by_key(|edit| edit.0);
        let start = fields[1].start;
        let mut parts = vec![Part::Syntax(format!(
            "pub fn llmlang_source_{pin} {prototype} -> core :: result :: Result < Vec < u8 > , LlmlangError > "
        ).into_bytes())];
        let mut cursor = 0;
        for (offset, size, syntax) in edits {
            if offset < cursor {
                return Err(invalid("overlapping owned Linux row rewrites"));
            }
            if offset != cursor {
                parts.push(Part::Source(start + cursor..start + offset));
            }
            parts.push(Part::Syntax(syntax));
            cursor = offset + size;
        }
        if cursor != source.len() {
            parts.push(Part::Source(start + cursor..fields[1].end));
        }
        Ok(parts)
    }

    pub fn rust(&self) -> Result<Vec<u8>> {
        let parts = self.parts()?;
        let mut output = Vec::with_capacity(capacity(&parts)?);
        for part in parts {
            match part {
                Part::Source(range) => output.extend_from_slice(&self.frame[range]),
                Part::Syntax(bytes) => output.extend(bytes),
            }
        }
        Ok(output)
    }

    pub fn source_bytes(&self) -> Result<usize> {
        Ok(self
            .parts()?
            .iter()
            .map(|part| match part {
                Part::Source(range) => range.len(),
                Part::Syntax(_) => 0,
            })
            .sum())
    }

    pub(super) fn canonical_body(&self) -> Result<serde_json::Value> {
        let parts = self.parts()?;
        Ok(serde_json::json!({
            "projection": self,
            "output_capacity": capacity(&parts)?,
            "recipe": parts,
            "allocation_denial": 2,
        }))
    }

    pub fn branch(&self, fallback: &ExprIf) -> Result<ExprIf> {
        let literal = |bytes: &[u8]| LitByteStr::new(bytes, proc_macro2::Span::call_site());
        let frame = literal(&self.frame);
        let links = literal(&self.links);
        let vectors = literal(&self.vectors);
        let fields = self.fields()?;
        let implementation = literal(&self.frame[fields[0].clone()]);
        let contract = literal(&self.frame[fields[2].clone()]);
        let signature = literal(&self.frame[fields[3].clone()]);
        let parts = self.parts()?;
        let capacity = capacity(&parts)?;
        let chunks = parts.into_iter().map(|part| match part {
            Part::Source(range) => {
                let start = proc_macro2::Literal::usize_unsuffixed(range.start);
                let end = proc_macro2::Literal::usize_unsuffixed(range.end);
                quote::quote!(&bytes[#start..#end])
            }
            Part::Syntax(bytes) => {
                let text = literal(&bytes);
                quote::quote!(&#text[..])
            }
        });
        let capacity = proc_macro2::Literal::usize_unsuffixed(capacity);
        Ok(parse_quote! {
            if mode == 11 && &args[1][..] == #implementation {
                let expected_frame = #frame;
                let expected_links = #links;
                let _vector_providers = #vectors;
                if bytes != expected_frame || &args[2][..] != #contract
                    || &args[3][..] != #signature || &links[..written] != expected_links {
                    return 1;
                }
                let reservation: Option<Allocation<U8>> = allocation::try_values(#capacity);
                let mut owned_source = match reservation { Some(owner) => owner, None => return 2 };
                let chunks = [#(#chunks),*];
                let mut chunk_index: USize = 0;
                while chunk_index < slice::len(&chunks[..]) {
                    let chunk = chunks[chunk_index];
                    let mut byte_index: USize = 0;
                    while byte_index < slice::len(chunk) {
                        match allocation::push(&mut owned_source, chunk[byte_index]) {
                            Ok(()) => (), Err(_) => return 2,
                        }
                        byte_index += 1;
                    }
                    chunk_index += 1;
                }
                allocation::into_values(owned_source)
            } else #fallback
        })
    }
}

pub(super) fn projected(block: &mut syn::Block) -> Option<&mut Box<Expr>> {
    let Stmt::Local(output) = block.stmts.get_mut(9)? else {
        return None;
    };
    let Expr::If(dispatch) = output.init.as_mut()?.expr.as_mut() else {
        return None;
    };
    dispatch.then_branch.stmts.iter_mut().find_map(|stmt| match stmt {
        Stmt::Local(local) if matches!(&local.pat, syn::Pat::Ident(ident) if ident.ident == "projected") => local.init.as_mut(),
        _ => None,
    }).map(|init| &mut init.expr)
}

/// Extract the opt-in branch without changing the stock continuation.
fn take_source_branch(block: &mut syn::Block) -> Result<Option<Projection>> {
    let Some(projected) = projected(block) else {
        return Ok(None);
    };
    let Expr::If(branch) = projected.as_ref() else {
        return Ok(None);
    };
    let Some(Stmt::Local(first)) = branch.then_branch.stmts.first() else {
        return Ok(None);
    };
    if !matches!(&first.pat, syn::Pat::Ident(ident) if ident.ident == "expected_frame") {
        return Ok(None);
    }
    let bytes = |at: usize| match branch.then_branch.stmts.get(at) {
        Some(Stmt::Local(local)) => local
            .init
            .as_ref()
            .and_then(|init| match init.expr.as_ref() {
                Expr::Lit(value) => match &value.lit {
                    Lit::ByteStr(bytes) => Some(bytes.value()),
                    _ => None,
                },
                _ => None,
            })
            .ok_or_else(|| invalid("owned Linux projector requires its exact metadata literals")),
        _ => Err(invalid("missing owned Linux projector metadata")),
    };
    let projection = Projection {
        frame: bytes(0)?,
        links: bytes(1)?,
        vectors: bytes(2)?,
    };
    let Some((_, next)) = &branch.else_branch else {
        return Err(invalid("missing stock dispatcher"));
    };
    let Expr::If(fallback) = next.as_ref() else {
        return Err(invalid("missing stock dispatcher"));
    };
    if projection.branch(fallback)?.to_token_stream().to_string()
        != branch.to_token_stream().to_string()
    {
        return Err(invalid(
            "changed owned Linux projection bounds or operations",
        ));
    }
    *projected = next.clone();
    Ok(Some(projection))
}

pub fn split(block: &mut syn::Block) -> Result<Vec<Projection>> {
    let mut result = Vec::new();
    while let Some(projection) = take_source_branch(block)? {
        let form = projection.form()?;
        if result
            .iter()
            .any(|item: &Projection| item.form().is_ok_and(|other| other == form))
        {
            return Err(invalid("duplicate owned Linux projection"));
        }
        result.push(projection);
    }
    Ok(result)
}

/// Separate an already lowered branch for comparison with the checked
/// source form. The caller checks its full token stream independently.
pub fn split_rust(block: &mut syn::Block) -> Result<ExprIf> {
    let projected =
        projected(block).ok_or_else(|| invalid("missing lowered owned Linux projection"))?;
    let Expr::If(branch) = projected.as_mut() else {
        return Err(invalid("invalid lowered owned Linux projection"));
    };
    let Some((_, next)) = &branch.else_branch else {
        return Err(invalid("missing lowered stock dispatcher"));
    };
    let (next, branch) = (next.clone(), branch.clone());
    *projected = next;
    Ok(branch)
}

/// Author the branch from a current SPG frame and the stock named launcher.
/// The ordinary authoring path still validates the generated source and pins.
pub fn author(source: &str, projections: &[Projection]) -> Result<String> {
    let mut block: syn::Block =
        syn::parse_str(source).map_err(|error| invalid(error.to_string()))?;
    if !split(&mut block)?.is_empty() {
        return Err(invalid(
            "expected stock launcher before adding owned Linux projection",
        ));
    }
    super::bootstrap_launcher::ordinary_launch_window(&block)?;
    let window = super::bootstrap_launcher::OWNED_COMMAND_WINDOW;
    if !projections.is_empty() {
        super::bootstrap_launcher::use_owned_command_window(&mut block);
    }
    for projection in projections.iter().rev() {
        if projection.frame.len() as u64 >= window {
            return Err(invalid(
                "owned Linux row cannot reach EOF in the selected receive window",
            ));
        }
        let Some(projected) = projected(&mut block) else {
            return Err(invalid("missing stock dispatcher"));
        };
        let Expr::If(fallback) = projected.as_ref() else {
            return Err(invalid("invalid stock dispatcher"));
        };
        *projected = Box::new(Expr::If(projection.branch(fallback)?));
    }
    Ok(block.to_token_stream().to_string())
}
